//! The test driver: a session played only with buttons, plus route helpers.

use std::collections::VecDeque;
use std::rc::Rc;

use dungeon_core::game::io::Waiting;
use dungeon_core::game::{Button, Event, Options, Prompt, Run, Session};
use dungeon_core::model::{Cell, CellKind, Facing, KindRef, Project};
use dungeon_core::script::Action;

/// The most ticks that one settle may take before the test fails.
const MAX_SETTLE: u32 = 20_000;

/// The test driver: the session plus where the test thinks the hero is.
pub struct Play {
    /// The game.
    pub s: Session,
    /// The project.
    pub p: Rc<Project>,
    /// Battles fought.
    pub battles: u16,
    /// Events the game sent.
    pub events: Vec<Event>,
}

impl Play {
    /// Start the sample game with the test options.
    pub fn new() -> Self {
        Self::with_save(None)
    }

    /// Start the sample game with the test options and the saved game `save`.
    pub fn with_save(save: Option<Run>) -> Self {
        let p = Rc::new(
            dungeon_core::io::import_upstream_json(include_str!(
                "../../../../tests/fixtures/default.json"
            ))
            .expect("the sample imports"),
        );
        let options = Options {
            ai: false,
            say_ticks: 4,
            save,
            ..Options::default()
        };
        let s = Session::new(Rc::clone(&p), options).expect("the sample starts");

        Self {
            s,
            p,
            battles: 0,
            events: Vec::new(),
        }
    }

    /// The run as the game published it last.
    pub fn run(&self) -> Run {
        self.s
            .view()
            .run
            .clone()
            .expect("the game publishes its run")
    }

    /// What the game waits for.
    pub fn prompt(&self) -> Prompt {
        self.s.view().prompt.clone()
    }

    /// Tick until the game waits for a press in a state that a test acts on.
    pub fn settle(&mut self) {
        for _ in 0..MAX_SETTLE {
            let ready = self.s.is_idle()
                && !matches!(self.prompt(), Prompt::Busy | Prompt::Say)
                && self.s.waiting() != Waiting::Done;
            if ready {
                self.events.extend(self.s.drain_events());
                return;
            }

            self.s.tick();
        }

        panic!(
            "the game did not settle: {:?}, {:?}",
            self.prompt(),
            self.s.waiting()
        );
    }

    /// Press `b`, then settle.
    pub fn press(&mut self, b: Button) {
        self.s.press(b);
        self.settle();
    }

    /// The hero's cell and facing.
    pub fn at(&self) -> (Cell, Facing) {
        let r = self.run();
        (r.at, r.face)
    }

    /// Turn to `f`.
    pub fn face(&mut self, f: Facing) {
        while self.at().1 != f {
            let b = if self.at().1.right() == f {
                Button::Right
            } else {
                Button::Left
            };
            self.press(b);
        }
    }

    /// Choose entry `index` of the open menu.
    pub fn choose(&mut self, index: usize) {
        loop {
            let Prompt::Menu { sel, .. } = self.prompt() else {
                panic!("no menu is open: {:?}", self.prompt());
            };
            if sel == index {
                break;
            }

            self.press(Button::Right);
        }

        self.press(Button::Ok);
    }

    /// Answer dialogue and battle prompts until the hero walks again.
    pub fn drive(&mut self) {
        for _ in 0..500 {
            match self.prompt() {
                Prompt::Explore | Prompt::Dead => return,
                Prompt::Menu { items, .. } => {
                    let pick = self.menu_pick(&items);
                    self.choose(pick);
                }
                _ => self.press(Button::Ok),
            }
        }

        panic!("the dialogue did not end");
    }

    /// The entry to pick in a menu: FIRE against ghosts, FIGHT otherwise, YES to questions.
    pub fn menu_pick(&self, items: &[String]) -> usize {
        let ghost = self
            .s
            .view()
            .lineup
            .as_ref()
            .is_some_and(|l| l.kind == "GHOST");
        match items.first().map(String::as_str) {
            Some("FIGHT") if ghost => 1,
            Some(f) if f.starts_with("HEAL") => 1,
            _ => 0,
        }
    }

    /// The live monster group on `cell` of the current level, if any.
    pub fn monster_on(&self, cell: Cell) -> Option<String> {
        let r = self.run();
        r.objects
            .iter()
            .find(|o| !o.gone && o.level == r.level && o.at == cell)
            .filter(|o| matches!(self.p.kind(&o.kind), Some(KindRef::Monster(_))))
            .map(|o| o.kind.clone())
    }

    /// Fight the group ahead.
    pub fn fight(&mut self) {
        self.battles += 1;
        self.press(Button::Up);
        assert!(self.s.view().lineup.is_some(), "a battle starts");
        self.drive();
        assert!(self.s.view().lineup.is_none(), "the battle ends");
        assert!(self.run().stats.hp > 0, "the hero wins the battle");
    }

    /// The live map character of `cell` on the current level.
    pub fn kind(&self, cell: Cell) -> CellKind<'_> {
        let r = self.run();
        let level = &self.p.levels[r.level];
        let theme = self.p.theme(&level.theme).expect("the level's texture set");
        if r.is_open(r.level, cell) {
            return theme.cell_kind(theme.open_as);
        }

        theme.cell_kind(level.cell(cell).unwrap_or('#'))
    }

    /// One step to the neighbour `to`: turn, fight, open, walk.
    pub fn step(&mut self, to: Cell) {
        let (at, _) = self.at();
        let f = Facing::ALL
            .into_iter()
            .find(|&f| at.step(f) == Some(to))
            .expect("the next cell is a neighbour");
        self.face(f);

        if self.monster_on(to).is_some() {
            self.fight();
            self.face(f);
        }

        if matches!(
            self.kind(to),
            CellKind::Door | CellKind::Locked | CellKind::Secret
        ) {
            self.press(Button::Ok);
        }

        self.press(Button::Up);
        assert_eq!(self.at().0, to, "a step to {to:?}");
    }

    /// Whether the test route may cross `cell`.
    pub fn walkable(&self, cell: Cell, keys: bool) -> bool {
        let r = self.run();
        let level = &self.p.levels[r.level];
        let open = match self.kind(cell) {
            CellKind::Open(_) | CellKind::Door | CellKind::Secret => true,
            CellKind::Locked => keys,
            _ => false,
        };
        let blocked = level
            .decor_at(cell)
            .and_then(|d| self.p.kind(&d.kind))
            .is_some_and(KindRef::blocks)
            || r.objects.iter().any(|o| {
                !o.gone
                    && o.level == r.level
                    && o.at == cell
                    && self
                        .p
                        .kind(&o.kind)
                        .is_some_and(|k| !matches!(k, KindRef::Monster(_)) && k.blocks())
            })
            || level
                .event_at(cell)
                .is_some_and(|e| e.actions.iter().any(|a| matches!(a, Action::Tele { .. })));

        open && !blocked
    }

    /// Walk the shortest route to `target`: breadth-first over walkable cells.
    pub fn walk_to(&mut self, target: Cell) {
        let start = self.at().0;
        if start == target {
            return;
        }

        let keys = self.run().keys > 0;
        let mut prev = std::collections::BTreeMap::from([(start, start)]);
        let mut queue = VecDeque::from([start]);
        while let Some(c) = queue.pop_front() {
            if c == target {
                break;
            }

            for f in Facing::ALL {
                if let Some(n) = c.step(f)
                    && !prev.contains_key(&n)
                    && self.walkable(n, keys)
                {
                    prev.insert(n, c);
                    queue.push_back(n);
                }
            }
        }

        let mut route = vec![target];
        while let Some(&c) = route.last().and_then(|c| prev.get(c)) {
            if c == start {
                break;
            }

            route.push(c);
        }

        assert!(prev.contains_key(&target), "no route to {target:?}");
        for c in route.into_iter().rev() {
            self.step(c);
        }
    }

    /// Walk next to the person on `cell`, face them and talk to the end.
    pub fn talk_to(&mut self, cell: Cell) {
        let keys = self.run().keys > 0;
        let (stand, f) = Facing::ALL
            .into_iter()
            .filter_map(|f| cell.step(f.back()).map(|c| (c, f)))
            .find(|&(c, _)| self.walkable(c, keys))
            .expect("a free cell next to the person");
        self.walk_to(stand);
        self.face(f);
        self.press(Button::Ok);
        self.drive();
    }

    /// Use what is ahead in direction `f`.
    pub fn use_toward(&mut self, f: Facing) {
        self.face(f);
        self.press(Button::Ok);
        self.drive();
    }

    /// Walk into the stairs ahead and check the arrival.
    pub fn stairs(&mut self, level: &str, at: Cell, f: Facing) {
        self.press(Button::Up);
        self.drive();
        let r = self.run();
        assert_eq!(self.p.levels[r.level].id, level, "arrived on {level}");
        assert_eq!((r.at, r.face), (at, f), "arrival cell on {level}");
    }

    /// The count of consumable `id`.
    pub fn item(&self, id: &str) -> u8 {
        let i = self
            .p
            .consumables
            .iter()
            .position(|c| c.id == id)
            .expect("the item exists");
        self.run().items[i]
    }

    /// Fill HP and MP.
    pub fn refill(&mut self) {
        self.s.poke(|r| {
            r.stats.hp = r.stats.max_hp;
            r.stats.mp = r.stats.max_mp;
        });
        self.settle();
    }

    /// Whether flag `f` is set.
    pub fn flag(&self, f: &str) -> bool {
        self.run().flags.contains(f)
    }
}
