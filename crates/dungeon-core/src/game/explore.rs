//! Exploration: the main loop, steps and turns, doors, events, people and the monsters'
//! moves. A port of the original `game.c`.

use crate::model::{Cell, CellKind, Facing, KindRef, Level, Start, Theme};

use super::{Button, Engine};

/// Monsters within this many steps move towards the hero.
const WAKE_DIST: u32 = 7;

/// Ticks of waiting after which the monsters move.
const IDLE_TICKS: u64 = 100;

/// How a move goes: forward, back or sideways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Forward: can use wall events, talk and bump.
    Forward,
    /// Backward.
    Back,
    /// Sideways, without a turn.
    Strafe,
}

impl<'p> Engine<'p> {
    /// The current level.
    pub(super) fn level(&self) -> Option<&'p Level> {
        self.p.levels.get(self.run.level)
    }

    /// The texture set of the current level.
    fn theme(&self) -> Option<&'p Theme> {
        self.p.theme(&self.level()?.theme)
    }

    /// The live map character of `cell`: the level map, or the open cell where something
    /// was opened.
    fn cell_char(&self, cell: Cell) -> Option<char> {
        let level = self.level()?;
        let ch = level.cell(cell)?;
        if self.run.is_open(self.run.level, cell) {
            return self.theme().map(|t| t.open_as);
        }

        Some(ch)
    }

    /// The live kind of `cell`.
    pub(super) fn cell_kind(&self, cell: Cell) -> Option<CellKind<'p>> {
        let ch = self.cell_char(cell)?;
        Some(self.theme()?.cell_kind(ch))
    }

    /// Whether `cell` is a wall, door or anything else solid. Off the map is solid.
    fn is_solid(&self, cell: Cell) -> bool {
        self.cell_kind(cell)
            .is_none_or(|k| k.is_solid() || k == CellKind::Unknown)
    }

    /// The kind of the live object `i`.
    pub(super) fn kind_of(&self, i: usize) -> Option<KindRef<'p>> {
        self.p.kind(&self.run.objects.get(i)?.kind)
    }

    /// The live monster group on `cell`, if any.
    fn monster_at(&self, cell: Cell) -> Option<usize> {
        let i = self.run.object_at(cell)?;
        matches!(self.kind_of(i), Some(KindRef::Monster(_))).then_some(i)
    }

    /// The scenery kind on `cell` of the current level, if it blocks.
    fn blocking_decor(&self, cell: Cell) -> Option<KindRef<'p>> {
        let d = self.level()?.decor_at(cell)?;
        self.p.kind(&d.kind).filter(|k| k.blocks())
    }

    /// The neighbour of the hero's cell in direction `dir`.
    fn neighbour(&self, dir: Facing) -> Option<Cell> {
        self.run.at.step(dir)
    }

    /// The main loop: battles, the ending, and one action per press.
    pub(super) async fn explore(&mut self) {
        loop {
            if self.ending_pending && !self.dead {
                self.ending().await;
                continue;
            }

            if let Some(b) = self.battle_pending.take()
                && !self.dead
            {
                self.face_towards(b).await;
                self.battle(b).await;
                if !self.dead {
                    self.draw_explore_hud();
                    self.redraw();
                }

                continue;
            }

            self.minimap_update();
            self.prompt = if self.dead {
                super::Prompt::Dead
            } else if self.map_open {
                super::Prompt::Map
            } else {
                super::Prompt::Explore
            };
            match self.press_or(IDLE_TICKS).await {
                Some(b) => self.on_press(b).await,
                None => self.idle(),
            }
        }
    }

    /// The monsters move while the hero waits.
    fn idle(&mut self) {
        if !self.dead && !self.map_open && self.monsters_turn() {
            self.redraw();
        }
    }

    /// Handle one press while exploring.
    async fn on_press(&mut self, b: Button) {
        if self.dead {
            if b == Button::Ok {
                self.continue_or_restart();
            }

            return;
        }

        if self.map_open {
            self.automap_press(b);
            return;
        }

        self.explore_press(b).await;
    }

    /// After death: load the save, or start again.
    fn continue_or_restart(&mut self) {
        if self.load_game() {
            self.message("YOU AWAKEN WHERE YOU|LAST SAVED...");
        } else {
            let start = self
                .opts
                .start
                .clone()
                .unwrap_or_else(|| self.p.start.clone());
            self.new_game(&start);
        }
    }

    /// A press while the automap is open.
    fn automap_press(&mut self, b: Button) {
        match b {
            Button::Ok | Button::Back | Button::Start => {
                self.map_open = false;
                self.clear_message();
                self.minimap_update();
                self.redraw();
            }
            Button::Left | Button::Right | Button::StepMode => self.toggle_step_mode(),
            Button::Up => {
                if self.run.stats.hp == self.run.stats.max_hp
                    && self.run.items.first().is_some_and(|&n| n > 0)
                {
                    self.message("YOU ARE ALREADY HEALTHY");
                } else if self.use_item(0)
                    && let Some(c) = self.p.consumables.first()
                {
                    self.message(&c.use_text.clone());
                }
            }
            _ => {}
        }
    }

    /// A press while walking around.
    async fn explore_press(&mut self, b: Button) {
        let face = self.run.face;
        match b {
            Button::Back | Button::Start => self.pause_menu().await,
            Button::StepMode => self.toggle_step_mode(),
            Button::Ok => {
                self.use_ahead().await;
                if self.battle_pending.is_none() && self.monsters_turn() {
                    self.redraw();
                }
            }
            Button::StrafeRight => self.start_move(face.right(), Step::Strafe).await,
            Button::StrafeLeft => self.start_move(face.left(), Step::Strafe).await,
            Button::Up => self.start_move(face, Step::Forward).await,
            Button::Down => self.start_move(face.back(), Step::Back).await,
            Button::Right => self.start_turn(true).await,
            Button::Left => self.start_turn(false).await,
        }
    }

    /// Switch between smooth and quick steps.
    fn toggle_step_mode(&mut self) {
        self.run.quick = !self.run.quick;
        self.message(if self.run.quick {
            "STEP MODE: QUICK"
        } else {
            "STEP MODE: SMOOTH"
        });
    }

    /// Try a step in direction `dir`: fight, talk, bump, or walk.
    async fn start_move(&mut self, dir: Facing, step: Step) {
        let Some(next) = self.neighbour(dir) else {
            return;
        };

        if step == Step::Forward
            && self.is_solid(next)
            && let Some(e) = self.wall_event(next)
        {
            self.run_event(e).await;
            self.run.counters.moves = self.run.counters.moves.saturating_add(1);
            return;
        }

        if let Some(i) = self.monster_at(next) {
            self.engage(i).await;
            return;
        }

        if self.bump_object(next, step).await {
            return;
        }

        if self.is_solid(next) || self.bump_decor(next) {
            self.bump(next, step).await;
            return;
        }

        self.walk_to(next).await;
    }

    /// Talk to a person ahead, or bump into a solid prop. Returns whether the move ends.
    async fn bump_object(&mut self, next: Cell, step: Step) -> bool {
        let Some(i) = self.run.object_at(next) else {
            return false;
        };

        match self.kind_of(i) {
            Some(KindRef::Npc(_)) if step == Step::Forward => {
                self.talk(i).await;
                true
            }
            Some(k) if k.blocks() => {
                self.run.counters.bumps = self.run.counters.bumps.saturating_add(1);
                if let KindRef::Prop(prop) = k
                    && let Some(text) = &prop.bump
                {
                    self.message(text);
                }

                true
            }
            _ => false,
        }
    }

    /// Whether solid scenery stands on `next`. Shows its bump text.
    fn bump_decor(&mut self, next: Cell) -> bool {
        let Some(k) = self.blocking_decor(next) else {
            return false;
        };

        if let KindRef::Decor(d) = k
            && let Some(text) = &d.bump
        {
            self.message(text);
        }

        true
    }

    /// Walk into something solid: a sound, a hint at doors, and a nudge.
    async fn bump(&mut self, next: Cell, step: Step) {
        self.run.counters.bumps = self.run.counters.bumps.saturating_add(1);
        self.sfx("BUMP");
        match self.cell_kind(next) {
            Some(CellKind::Door) => self.message("A HEAVY DOOR. PRESS B|TO OPEN IT"),
            Some(CellKind::Locked) => self.message("THIS DOOR IS LOCKED"),
            _ => {}
        }

        if step == Step::Forward {
            let here = Self::camera(self.run.at, self.run.face);
            let there = Self::camera(next, self.run.face);
            let ticks = self.move_ticks() / 3;
            self.animate(here.lerp(there, 0.17), ticks).await;
            self.animate(here, ticks).await;
        }
    }

    /// Step onto `next`, then run what happens there.
    async fn walk_to(&mut self, next: Cell) {
        let ticks = self.move_ticks();
        self.animate(Self::camera(next, self.run.face), ticks).await;
        self.run.at = next;
        self.run.counters.moves = self.run.counters.moves.saturating_add(1);
        self.sfx("STEP");
        self.enter_cell().await;

        if self.battle_pending.is_none() && self.monsters_turn() {
            self.redraw();
        }
    }

    /// Turn a quarter to the right or left.
    async fn start_turn(&mut self, right: bool) {
        self.turn(right).await;
        self.run.counters.turns = self.run.counters.turns.saturating_add(1);
        if self.battle_pending.is_none() && self.monsters_turn() {
            self.redraw();
        }
    }

    /// One animated quarter turn.
    async fn turn(&mut self, right: bool) {
        let face = if right {
            self.run.face.right()
        } else {
            self.run.face.left()
        };
        let ticks = self.move_ticks();
        self.animate(Self::camera(self.run.at, face), ticks).await;
        self.run.face = face;
    }

    /// Turn to face the monster group `i`, then the battle starts.
    async fn engage(&mut self, i: usize) {
        self.battle_pending = Some(i);
        self.face_towards(i).await;
    }

    /// Turn, animated, to face object `i`, which stands next to the hero.
    async fn face_towards(&mut self, i: usize) {
        let Some(o) = self.run.objects.get(i) else {
            return;
        };

        let (dx, dy) = (
            i32::from(o.at.x) - i32::from(self.run.at.x),
            i32::from(o.at.y) - i32::from(self.run.at.y),
        );
        let want = match (dx.signum(), dy.signum()) {
            (_, -1) => Facing::N,
            (1, _) => Facing::E,
            (_, 1) => Facing::S,
            _ => Facing::W,
        };

        if self.run.face.left() == want {
            self.turn(false).await;
        }

        while self.run.face != want {
            self.turn(true).await;
        }
    }

    /// The hero arrived on a cell: mark it and run its event.
    async fn enter_cell(&mut self) {
        self.run.mark_visited();
        self.clear_message();
        if let Some(e) = self.event_index(self.run.at) {
            self.run_event(e).await;
        }
    }

    /// The index of the event on `cell` of the current level.
    fn event_index(&self, cell: Cell) -> Option<usize> {
        self.level()?.events.iter().position(|e| e.at == cell)
    }

    /// Whether event `e` of the current level is a one-time event that already ran.
    fn is_spent(&self, e: usize) -> bool {
        let once = self
            .level()
            .and_then(|l| l.events.get(e))
            .is_some_and(|ev| ev.once);
        once && self.run.done.contains(&(self.run.level, e))
    }

    /// The event on the solid cell `cell`, if it can still run.
    fn wall_event(&self, cell: Cell) -> Option<usize> {
        self.event_index(cell).filter(|&e| !self.is_spent(e))
    }

    /// Run event `e` of the current level. Returns whether it ran.
    async fn run_event(&mut self, e: usize) -> bool {
        if self.is_spent(e) {
            return false;
        }

        let Some(ev) = self.level().and_then(|l| l.events.get(e)) else {
            return false;
        };

        self.run.done.insert((self.run.level, e));
        self.run_script(&ev.actions, ev.at).await;
        true
    }

    /// Talk to the person `i`: run their talk script.
    async fn talk(&mut self, i: usize) {
        let (Some(KindRef::Npc(npc)), Some(at)) =
            (self.kind_of(i), self.run.objects.get(i).map(|o| o.at))
        else {
            return;
        };

        self.clear_message();
        self.run_script(&npc.talk, at).await;
    }

    /// Whether a monster can step onto `cell`.
    fn monster_can_enter(&self, cell: Cell) -> bool {
        !self.is_solid(cell)
            && cell != self.run.at
            && self.blocking_decor(cell).is_none()
            && self.run.object_at(cell).is_none()
    }

    /// One monster turn: each awake monster steps towards the hero, and one that reaches
    /// the hero starts a battle. Returns whether anything moved.
    pub(super) fn monsters_turn(&mut self) -> bool {
        if !self.opts.ai || self.dead || self.battle_pending.is_some() {
            return false;
        }

        let mut changed = false;
        for i in 0..self.run.objects.len() {
            match self.monster_step(i) {
                MonsterMove::Moved => changed = true,
                MonsterMove::Attacks => {
                    self.attack_from(i);
                    return false;
                }
                MonsterMove::Stays => {}
            }
        }

        changed
    }

    /// A monster next to the hero attacks: the battle starts at the next quiet moment.
    fn attack_from(&mut self, i: usize) {
        if let Some(KindRef::Monster(m)) = self.kind_of(i) {
            self.message(&m.attack);
        }

        self.battle_pending = Some(i);
    }

    /// Move monster `i` one step towards the hero, if it is awake.
    fn monster_step(&mut self, i: usize) -> MonsterMove {
        let Some(KindRef::Monster(m)) = self.kind_of(i) else {
            return MonsterMove::Stays;
        };
        let Some(o) = self.run.objects.get_mut(i) else {
            return MonsterMove::Stays;
        };
        if o.gone || o.level != self.run.level {
            return MonsterMove::Stays;
        }

        if o.stun > 0 {
            o.stun -= 1;
            return MonsterMove::Stays;
        }

        let from = o.at;
        let (dx, dy) = (
            i32::from(self.run.at.x) - i32::from(from.x),
            i32::from(self.run.at.y) - i32::from(from.y),
        );
        let dist = dx.unsigned_abs() + dy.unsigned_abs();
        if dist > WAKE_DIST || (m.boss && dist > 1) {
            return MonsterMove::Stays;
        }

        if dist == 1 {
            return MonsterMove::Attacks;
        }

        match self.monster_target(from, dx, dy) {
            Some(to) => {
                if let Some(o) = self.run.objects.get_mut(i) {
                    o.at = to;
                }

                MonsterMove::Moved
            }
            None => MonsterMove::Stays,
        }
    }

    /// Where a monster on `from` steps, `dx`/`dy` from the hero: the longer axis first, then
    /// the other one.
    fn monster_target(&self, from: Cell, dx: i32, dy: i32) -> Option<Cell> {
        let toward = |cell: Cell, x: i32, y: i32| {
            let nx = u8::try_from(i32::from(cell.x) + x.signum()).ok()?;
            let ny = u8::try_from(i32::from(cell.y) + y.signum()).ok()?;
            Some(Cell::new(nx, ny))
        };
        let (first, second) = if dx.abs() >= dy.abs() {
            ((dx, 0), (0, dy))
        } else {
            ((0, dy), (dx, 0))
        };

        [first, second]
            .into_iter()
            .filter(|&(x, y)| x != 0 || y != 0)
            .filter_map(|(x, y)| toward(from, x, y))
            .find(|&c| self.monster_can_enter(c))
    }

    /// The use button: fight, talk, trade, run a wall event, or open a door.
    async fn use_ahead(&mut self) {
        self.run.counters.uses = self.run.counters.uses.saturating_add(1);
        let Some(next) = self.neighbour(self.run.face) else {
            return;
        };

        if let Some(i) = self.monster_at(next) {
            self.engage(i).await;
            return;
        }

        if let Some(i) = self.run.object_at(next) {
            match self.kind_of(i) {
                Some(KindRef::Npc(_)) => return self.talk(i).await,
                Some(KindRef::Prop(prop)) if prop.shop => {
                    self.shop().await;
                    self.draw_explore_hud();
                    return;
                }
                _ => {}
            }
        }

        if let Some(e) = self.wall_event(next) {
            self.run_event(e).await;
            return;
        }

        self.use_cell(next);
    }

    /// Open the door, locked door or secret wall on `next`.
    fn use_cell(&mut self, next: Cell) {
        let text = match self.cell_kind(next) {
            Some(CellKind::Door) => "THE DOOR CREAKS OPEN",
            Some(CellKind::Locked) if self.run.keys > 0 => {
                self.run.keys -= 1;
                "THE KEY TURNS. THE DOOR|SWINGS OPEN"
            }
            Some(CellKind::Locked) => {
                self.sfx("BUMP");
                self.message("LOCKED. YOU NEED A KEY");
                return;
            }
            Some(CellKind::Secret) => "THE WALL SLIDES AWAY!|A SECRET PASSAGE",
            _ => {
                self.message("NOTHING TO USE HERE");
                return;
            }
        };

        self.run.open(next);
        self.sfx("DOOR");
        self.message(text);
        self.draw_inventory();
        self.redraw();
    }

    /// Go to level `level` at `cell`, facing `face`.
    pub(super) fn change_level(&mut self, level: usize, cell: Cell, face: Facing) {
        if level >= self.p.levels.len() {
            return;
        }

        self.run.level = level;
        self.run.at = cell;
        self.run.face = face;
        self.run.mark_visited();
        self.enter_level();
    }

    /// Music and palette of the current level.
    pub(super) fn enter_level(&mut self) {
        if let Some(l) = self.level() {
            self.palette.clone_from(&l.palette);
            self.music(&l.music);
        }
    }

    /// A new game from `start`.
    pub(super) fn new_game(&mut self, start: &Start) {
        self.run = super::Run::new(self.p, start, self.opts.seed);
        self.dead = false;
        self.map_open = false;
        self.battle_pending = None;
        self.ending_pending = false;
        self.overlay = None;
        self.lineup = None;
        self.enter_level();
        self.draw_explore_hud();
        self.message(&self.p.text.intro.clone());
        self.redraw();
    }

    /// Open the automap.
    pub(super) fn open_automap(&mut self) {
        self.map_open = true;
        self.message("THE MAP. C TO CLOSE|L/R: STEP MODE");
        self.minimap_update();
    }
}

/// What a monster does in its turn.
enum MonsterMove {
    /// It stays where it is.
    Stays,
    /// It stepped.
    Moved,
    /// It stands next to the hero and attacks.
    Attacks,
}
