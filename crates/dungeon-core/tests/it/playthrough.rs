//! The whole sample quest, played only with buttons: a port of the original `play.py`.
//!
//! Monsters do not move and the hero is strong, so the route is fixed. Monsters on the route
//! are fought (FIGHT, or FIRE against ghosts). Route: the old guard, the secret wall, the
//! key, the locked door, the gardens, the stairs, the crypt, the mines with Brom's deal and
//! two levers, the catacombs, the Lich King, the crown, the ending, the title and the
//! automap.

use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;

use dungeon_core::game::io::Waiting;
use dungeon_core::game::{Button, Event, Options, Prompt, Run, Session};
use dungeon_core::model::{Cell, CellKind, Facing, KindRef, Project};
use dungeon_core::script::Action;

/// The most ticks that one settle may take before the test fails.
const MAX_SETTLE: u32 = 20_000;

/// The test driver: the session plus where the test thinks the hero is.
struct Play {
    /// The game.
    s: Session,
    /// The project.
    p: Rc<Project>,
    /// Battles fought.
    battles: u16,
    /// Events the game sent.
    events: Vec<Event>,
}

impl Play {
    /// Start the sample game with the test options.
    fn new() -> Self {
        let p = Rc::new(
            dungeon_core::io::import_upstream_json(include_str!(
                "../../../../tests/fixtures/default.json"
            ))
            .expect("the sample imports"),
        );
        let options = Options {
            ai: false,
            say_ticks: 4,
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
    fn run(&self) -> Run {
        self.s
            .view()
            .run
            .clone()
            .expect("the game publishes its run")
    }

    /// What the game waits for.
    fn prompt(&self) -> Prompt {
        self.s.view().prompt.clone()
    }

    /// Tick until the game waits for a press in a state that a test acts on.
    fn settle(&mut self) {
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
    fn press(&mut self, b: Button) {
        self.s.press(b);
        self.settle();
    }

    /// The hero's cell and facing.
    fn at(&self) -> (Cell, Facing) {
        let r = self.run();
        (r.at, r.face)
    }

    /// Turn to `f`.
    fn face(&mut self, f: Facing) {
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
    fn choose(&mut self, index: usize) {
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
    fn drive(&mut self) {
        for _ in 0..500 {
            match self.prompt() {
                Prompt::Explore => return,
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
    fn menu_pick(&self, items: &[String]) -> usize {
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
    fn monster_on(&self, cell: Cell) -> Option<String> {
        let r = self.run();
        r.objects
            .iter()
            .find(|o| !o.gone && o.level == r.level && o.at == cell)
            .filter(|o| matches!(self.p.kind(&o.kind), Some(KindRef::Monster(_))))
            .map(|o| o.kind.clone())
    }

    /// Fight the group ahead.
    fn fight(&mut self) {
        self.battles += 1;
        self.press(Button::Up);
        assert!(self.s.view().lineup.is_some(), "a battle starts");
        self.drive();
        assert!(self.s.view().lineup.is_none(), "the battle ends");
        assert!(self.run().stats.hp > 0, "the hero wins the battle");
    }

    /// The live map character of `cell` on the current level.
    fn kind(&self, cell: Cell) -> CellKind<'_> {
        let r = self.run();
        let level = &self.p.levels[r.level];
        let theme = self.p.theme(&level.theme).expect("the level's texture set");
        if r.is_open(r.level, cell) {
            return theme.cell_kind(theme.open_as);
        }

        theme.cell_kind(level.cell(cell).unwrap_or('#'))
    }

    /// One step to the neighbour `to`: turn, fight, open, walk.
    fn step(&mut self, to: Cell) {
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
    fn walkable(&self, cell: Cell, keys: bool) -> bool {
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
    fn walk_to(&mut self, target: Cell) {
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
    fn talk_to(&mut self, cell: Cell) {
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
    fn use_toward(&mut self, f: Facing) {
        self.face(f);
        self.press(Button::Ok);
        self.drive();
    }

    /// Walk into the stairs ahead and check the arrival.
    fn stairs(&mut self, level: &str, at: Cell, f: Facing) {
        self.press(Button::Up);
        self.drive();
        let r = self.run();
        assert_eq!(self.p.levels[r.level].id, level, "arrived on {level}");
        assert_eq!((r.at, r.face), (at, f), "arrival cell on {level}");
    }

    /// The count of consumable `id`.
    fn item(&self, id: &str) -> u8 {
        let i = self
            .p
            .consumables
            .iter()
            .position(|c| c.id == id)
            .expect("the item exists");
        self.run().items[i]
    }

    /// Fill HP and MP.
    fn refill(&mut self) {
        self.s.poke(|r| {
            r.stats.hp = r.stats.max_hp;
            r.stats.mp = r.stats.max_mp;
        });
        self.settle();
    }

    /// Whether flag `f` is set.
    fn flag(&self, f: &str) -> bool {
        self.run().flags.contains(f)
    }
}

/// The keep: the old guard, the secret passage, the iron key, the gardens, the stairs down.
fn keep(g: &mut Play) {
    let pot = g.item("POTION");
    g.talk_to(Cell::new(10, 8));
    assert_eq!(g.run().flags, BTreeSet::from(["MET_GUARD".to_owned()]));
    assert_eq!(g.item("POTION"), pot + 2, "the guard's two potions");

    g.walk_to(Cell::new(12, 5));
    g.use_toward(Facing::E);
    assert!(
        g.run().is_open(0, Cell::new(13, 5)),
        "the secret wall opened"
    );
    g.walk_to(Cell::new(14, 1));
    assert_eq!(g.run().keys, 1, "the key chamber");
    g.walk_to(Cell::new(14, 16));
    assert_eq!(g.run().keys, 0, "the locked door took the key");
    g.walk_to(Cell::new(1, 25));
    assert_eq!(g.run().keys, 1, "the key in the hedge maze");
    g.walk_to(Cell::new(26, 29));
    assert_eq!(g.run().keys, 0, "the mausoleum door");
    g.face(Facing::S);
    g.stairs("CRYPT", Cell::new(14, 14), Facing::N);
}

/// The crypt: Sister Mara, the silver key, the vaults, the stairs to the mines.
fn crypt(g: &mut Play) {
    g.talk_to(Cell::new(7, 9));
    assert!(g.flag("MET_MARA"));
    g.walk_to(Cell::new(29, 14));
    assert_eq!(g.run().keys, 1, "the silver key");
    g.walk_to(Cell::new(1, 17));
    assert_eq!(g.run().keys, 0, "into the deep vaults");
    g.walk_to(Cell::new(29, 29));
    g.face(Facing::S);
    g.stairs("MINES", Cell::new(1, 1), Facing::S);
}

/// The mines: Brom's deal, the locket for Mara, the two levers, the stairs down.
fn mines(g: &mut Play) {
    g.walk_to(Cell::new(2, 13));
    g.s.poke(|r| r.stats.gold = 100);
    g.settle();
    g.talk_to(Cell::new(1, 13));
    assert!(
        g.flag("MET_BROM") && g.flag("HAVE_LOCKET") && g.flag("SHORTCUT"),
        "Brom's flags"
    );
    assert!(
        g.run().is_open(2, Cell::new(8, 12)),
        "Brom's blast opened the shortcut"
    );
    assert_eq!(g.run().stats.gold, 70, "paid 30 gold");
    g.talk_to(Cell::new(1, 13));

    g.walk_to(Cell::new(1, 1));
    g.face(Facing::N);
    g.stairs("CRYPT", Cell::new(29, 29), Facing::N);
    let eli = g.item("ELIXIR");
    g.talk_to(Cell::new(7, 9));
    assert!(
        g.flag("LOCKET_RETURNED") && !g.flag("HAVE_LOCKET"),
        "the locket returned"
    );
    assert_eq!(g.item("ELIXIR"), eli + 1, "Mara's elixir");
    let s = g.run().stats;
    assert_eq!(s.hp, s.max_hp, "Mara's blessing heals");
    g.walk_to(Cell::new(29, 29));
    g.face(Facing::S);
    g.stairs("MINES", Cell::new(1, 1), Facing::S);

    g.walk_to(Cell::new(1, 11));
    g.use_toward(Facing::S);
    assert!(g.run().is_open(2, Cell::new(4, 13)), "the first lever");
    g.walk_to(Cell::new(29, 13));
    g.use_toward(Facing::E);
    assert!(g.run().is_open(2, Cell::new(20, 30)), "the second lever");
    g.refill();
    g.walk_to(Cell::new(26, 30));
    g.face(Facing::S);
    g.stairs("CATACOMBS", Cell::new(13, 13), Facing::W);
}

/// The catacombs: Sir Cedric, the bone key, the Lich King, the crown and the ending.
fn catacombs(g: &mut Play) {
    let pot = g.item("POTION");
    g.talk_to(Cell::new(12, 14));
    assert_eq!(
        g.item("POTION"),
        (pot + 3).min(99),
        "Cedric's three potions"
    );
    let r = g.run();
    assert!(
        !r.objects
            .iter()
            .any(|o| !o.gone && o.level == 3 && o.at == Cell::new(12, 14)),
        "Cedric fades away"
    );

    g.walk_to(Cell::new(29, 19));
    assert_eq!(g.run().keys, 1, "the bone key");
    g.refill();
    g.walk_to(Cell::new(5, 2));
    g.use_toward(Facing::W);
    g.walk_to(Cell::new(1, 2));
}

/// The ending, the title, a new game and the automap.
fn ending(g: &mut Play) {
    assert!(
        g.run().counters.kills >= g.battles,
        "every battle ended in kills"
    );
    for _ in 0..50 {
        if g.events.contains(&Event::Won) {
            break;
        }

        g.press(Button::Ok);
    }

    assert!(g.events.contains(&Event::Won), "the ending ran");
    assert_eq!(g.prompt(), Prompt::Title, "back on the title screen");

    g.press(Button::Start);
    assert_eq!(g.prompt(), Prompt::Explore, "a new game");
    g.press(Button::Back);
    g.choose(0);
    assert!(g.s.view().automap, "the automap is open");
    g.press(Button::Back);
    assert!(!g.s.view().automap, "the automap is closed");
}

/// The whole quest.
#[test]
fn playthrough() {
    let mut g = Play::new();
    g.settle();
    assert_eq!(g.prompt(), Prompt::Title, "the title screen");
    g.press(Button::Start);
    g.s.poke(|r| {
        r.quick = true;
        r.stats.atk = 60;
        r.stats.max_hp = 99;
        r.stats.hp = 99;
        r.stats.max_mp = 99;
        r.stats.mp = 99;
    });
    g.settle();

    keep(&mut g);
    crypt(&mut g);
    mines(&mut g);
    catacombs(&mut g);
    ending(&mut g);
    assert!(g.battles > 0, "the route has battles");
}
