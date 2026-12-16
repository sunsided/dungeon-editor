//! The state of one game: everything a save holds.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{Cell, Facing, Project, Start};

/// The hero's numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    /// Hit points now, 0 to [`Stats::max_hp`].
    pub hp: u8,
    /// The most hit points, at most 99.
    pub max_hp: u8,
    /// Magic points now, 0 to [`Stats::max_mp`].
    pub mp: u8,
    /// The most magic points, at most 99.
    pub max_mp: u8,
    /// The experience level, from 1.
    pub level: u8,
    /// The attack without the weapon.
    pub atk: u8,
    /// The defence without the armour.
    pub df: u8,
    /// Experience points.
    pub xp: u16,
    /// Gold.
    pub gold: u16,
}

/// The counters that the ending shows and that tests read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counters {
    /// Steps taken.
    pub moves: u16,
    /// Quarter turns.
    pub turns: u16,
    /// Walks into walls and solid things.
    pub bumps: u16,
    /// Presses of the use button.
    pub uses: u16,
    /// Enemies defeated.
    pub kills: u16,
    /// Hits that the hero took.
    pub hits_taken: u16,
}

/// An object of a level at run time: a monster group, a prop or a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Obj {
    /// The index of the level.
    pub level: usize,
    /// The kind id.
    pub kind: String,
    /// The cell it stands on. Monsters move.
    pub at: Cell,
    /// The group size of a monster group.
    pub n: u8,
    /// Monster turns left before a monster that the hero ran from moves again.
    pub stun: u8,
    /// The object is gone: defeated, taken or faded away.
    pub gone: bool,
}

/// What changed on one level since the game started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelState {
    /// Cells that were opened: doors, secret walls and cells of `OPEN` actions.
    pub opened: BTreeSet<Cell>,
    /// Cells that the hero stood on: the automap and the minimap show them.
    pub visited: BTreeSet<Cell>,
}

/// The whole state of one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// The index of the current level.
    pub level: usize,
    /// The cell the hero stands on.
    pub at: Cell,
    /// The direction the hero faces.
    pub face: Facing,
    /// The hero's numbers.
    pub stats: Stats,
    /// The count of each consumable, by index into the project's consumables. At most 99.
    pub items: Vec<u8>,
    /// Keys, at most 99.
    pub keys: u8,
    /// The weapon: an index into the project's weapons.
    pub weapon: u8,
    /// The armour: an index into the project's armours.
    pub armor: u8,
    /// The quest flags that are set.
    pub flags: BTreeSet<String>,
    /// The quest is won.
    pub won: bool,
    /// Short step and turn animations.
    pub quick: bool,
    /// All objects of all levels.
    pub objects: Vec<Obj>,
    /// The one-time events that ran: level index and event index.
    pub done: BTreeSet<(usize, usize)>,
    /// The state of each level, by level index.
    pub maps: Vec<LevelState>,
    /// The counters.
    pub counters: Counters,
    /// The state of the random generator. Never 0.
    pub rng: u8,
}

impl Run {
    /// A new game of `project`: the hero at `start`, every object in its place.
    #[must_use]
    pub fn new(project: &Project, start: &Start, seed: u8) -> Self {
        let level = project.level_index(&start.level).unwrap_or(0);
        let hero = &project.player;
        let objects = project
            .levels
            .iter()
            .enumerate()
            .flat_map(|(li, l)| {
                l.objects.iter().map(move |o| Obj {
                    level: li,
                    kind: o.kind.clone(),
                    at: o.cell(),
                    n: o.count,
                    stun: 0,
                    gone: false,
                })
            })
            .collect();

        let mut run = Self {
            level,
            at: start.cell(),
            face: start.face,
            stats: Stats {
                hp: hero.hp,
                max_hp: hero.hp,
                mp: hero.mp,
                max_mp: hero.mp,
                level: 1,
                atk: hero.atk,
                df: hero.df,
                xp: 0,
                gold: 0,
            },
            items: project.consumables.iter().map(|c| c.start).collect(),
            keys: hero.keys,
            weapon: 0,
            armor: 0,
            flags: BTreeSet::new(),
            won: false,
            quick: false,
            objects,
            done: BTreeSet::new(),
            maps: vec![LevelState::default(); project.levels.len()],
            counters: Counters::default(),
            rng: if seed == 0 { 0x5A } else { seed },
        };
        run.mark_visited();
        run
    }

    /// The next random number, 0 to 255: the 8-bit xorshift of the original game.
    pub fn rnd(&mut self) -> u8 {
        let mut r = self.rng;
        r ^= r << 3;
        r ^= r >> 5;
        r ^= r << 1;
        self.rng = if r == 0 { 0x5A } else { r };
        self.rng
    }

    /// Mix a button press into the random generator, as the original game does.
    pub fn stir(&mut self, value: u8) {
        let r = self.rng.wrapping_add(value);
        self.rng = if r == 0 { 0x5A } else { r };
    }

    /// The state of the current level.
    fn level_state(&mut self) -> Option<&mut LevelState> {
        self.maps.get_mut(self.level)
    }

    /// Mark the hero's cell as visited.
    pub fn mark_visited(&mut self) {
        let at = self.at;
        if let Some(s) = self.level_state() {
            s.visited.insert(at);
        }
    }

    /// Open `cell` of the current level for good.
    pub fn open(&mut self, cell: Cell) {
        if let Some(s) = self.level_state() {
            s.opened.insert(cell);
        }
    }

    /// Whether `cell` of level `level` was opened.
    #[must_use]
    pub fn is_open(&self, level: usize, cell: Cell) -> bool {
        self.maps
            .get(level)
            .is_some_and(|s| s.opened.contains(&cell))
    }

    /// Whether the hero stood on `cell` of level `level`.
    #[must_use]
    pub fn is_visited(&self, level: usize, cell: Cell) -> bool {
        self.maps
            .get(level)
            .is_some_and(|s| s.visited.contains(&cell))
    }

    /// The index of the live object on `cell` of the current level, if any.
    #[must_use]
    pub fn object_at(&self, cell: Cell) -> Option<usize> {
        self.objects
            .iter()
            .position(|o| !o.gone && o.level == self.level && o.at == cell)
    }

    /// Whether this run belongs to `project`: every index and kind it holds exists there.
    /// A save from an older version of the game may not fit.
    #[must_use]
    pub fn fits(&self, project: &Project) -> bool {
        let level_ok = |l: usize| l < project.levels.len();
        level_ok(self.level)
            && self.items.len() == project.consumables.len()
            && self.maps.len() == project.levels.len()
            && self
                .objects
                .iter()
                .all(|o| level_ok(o.level) && project.kind(&o.kind).is_some())
            && usize::from(self.weapon) < project.weapons.len().max(1)
            && usize::from(self.armor) < project.armors.len().max(1)
    }

    /// Add `n` to a count that stops at 99.
    pub fn give(count: &mut u8, n: u8) {
        *count = count.saturating_add(n).min(99);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of the sample game survives a NOVA round trip.
    #[test]
    fn run_round_trips() {
        let p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        let mut run = Run::new(&p, &p.start, 1);
        run.flags.insert("MET_GUARD".into());
        run.done.insert((0, 3));
        run.open(Cell::new(13, 5));

        let text = novafile::serde::to_string(&run).expect("a run serialises");
        let back: Run = novafile::serde::from_str(&text).expect("a run parses back");
        assert_eq!(back, run);
    }

    /// A save fits the game it came from, and not a game with other items or levels.
    #[test]
    fn save_fits_only_its_game() {
        let mut p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        let run = Run::new(&p, &p.start, 1);
        assert!(run.fits(&p));

        p.consumables.pop();
        assert!(!run.fits(&p), "a consumable was removed");
    }

    /// The generator never sticks at 0.
    #[test]
    fn rnd_never_zero() {
        let p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        let mut run_rng = Run::new(&p, &p.start, 0);
        for _ in 0..1000 {
            assert_ne!(run_rng.rnd(), 0);
        }
    }
}
