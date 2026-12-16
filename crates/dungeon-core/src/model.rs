//! The project: everything a game is made of.
//!
//! The model follows the upstream editor's project file closely, so the upstream sample game
//! imports without loss. Positional upstream arrays (events, objects, script actions) are
//! named structs and enums here. Ids are UPPERCASE words; links between parts are by id.

mod art;
mod audio;
mod items;
mod kinds;
mod level;
mod limits;
mod theme;

pub use art::{Font, Hud, Palette, Pixels, TRANSPARENT, Texts, Title, TitleMode, scale_channel};
pub use audio::{Instrument, MusicRoles, Song, Sound};
pub use items::{Consumable, Gains, Gear, Hero, Loot, SpellCost};
pub use kinds::{Decor, KindRef, Monster, Npc, Prop, Spell, SpellArmor, SpriteSize};
pub use level::{Event, Level, Placed, Scenery, Shop};
pub use limits::Limits;
pub use theme::{CellKind, Flat, OpenCell, Theme, Wall};

use serde::{Deserialize, Serialize};

/// The current version of the NOVA project format.
pub const FORMAT_VERSION: u32 = 1;

/// A whole game project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// The project format version. See [`FORMAT_VERSION`].
    pub version: u32,
    /// Engine and content limits. The defaults are those of the original Genesis engine.
    #[serde(default)]
    pub limits: Limits,
    /// Texture sets: walls, doors, floors, ceilings and sky.
    pub themes: Vec<Theme>,
    /// Sprite size classes, used by monsters, props, people and scenery.
    pub sizes: Vec<SpriteSize>,
    /// Monsters that fight the hero.
    pub monsters: Vec<Monster>,
    /// Props: chests, keys, merchants and other objects.
    pub props: Vec<Prop>,
    /// People the hero can talk to.
    pub npcs: Vec<Npc>,
    /// Scenery: sprites that only decorate a cell, and can block it.
    pub decor: Vec<Decor>,
    /// Weapons, in shop order. The first one is the starting weapon.
    pub weapons: Vec<Gear>,
    /// Armours, in shop order. The first one is the starting armour.
    pub armors: Vec<Gear>,
    /// Consumable items, such as potions.
    pub consumables: Vec<Consumable>,
    /// The item that monsters drop after a battle.
    pub loot: Loot,
    /// The hero's start stats and level-up rules.
    pub player: Hero,
    /// The levels, in order.
    pub levels: Vec<Level>,
    /// Where the hero starts.
    pub start: Start,
    /// Fixed texts: intro, ending, title logo.
    pub text: Texts,
    /// Sound effects. The first nine are the engine roles of [`Sound::ENGINE_ROLES`].
    pub sounds: Vec<Sound>,
    /// Instruments that songs use for lead and bass.
    pub instruments: Vec<Instrument>,
    /// Songs.
    pub songs: Vec<Song>,
    /// The songs for the fixed game situations.
    pub music: MusicRoles,
    /// The screen layouts as text. See the `[explore]` and other sections inside.
    pub screens: String,
    /// Palettes of 16 colours.
    pub palettes: Vec<Palette>,
    /// The id of the palette for the HUD and menus.
    pub hud_palette: String,
    /// The text font.
    pub font: Font,
    /// The HUD tiles: background, frame and battle arrow.
    pub hud: Hud,
    /// The title screen.
    pub title: Title,
}

/// A direction on the map. North is towards row 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Facing {
    /// Towards row 0.
    #[default]
    N,
    /// Towards higher columns.
    E,
    /// Towards higher rows.
    S,
    /// Towards column 0.
    W,
}

impl Facing {
    /// All directions in clockwise order from north.
    pub const ALL: [Facing; 4] = [Facing::N, Facing::E, Facing::S, Facing::W];

    /// The direction for an upstream number: 0 north, 1 east, 2 south, 3 west.
    ///
    /// Only the two low bits count, as in the upstream engine.
    #[must_use]
    pub fn from_index(i: u8) -> Self {
        Self::ALL[usize::from(i & 3)]
    }

    /// The upstream number of this direction: 0 north, 1 east, 2 south, 3 west.
    #[must_use]
    pub fn index(self) -> u8 {
        match self {
            Self::N => 0,
            Self::E => 1,
            Self::S => 2,
            Self::W => 3,
        }
    }

    /// The direction after a quarter turn clockwise.
    #[must_use]
    pub fn right(self) -> Self {
        Self::from_index(self.index().wrapping_add(1))
    }

    /// The direction after a quarter turn counter-clockwise.
    #[must_use]
    pub fn left(self) -> Self {
        Self::from_index(self.index().wrapping_add(3))
    }

    /// The opposite direction.
    #[must_use]
    pub fn back(self) -> Self {
        Self::from_index(self.index().wrapping_add(2))
    }

    /// The column and row step of one move in this direction.
    #[must_use]
    pub fn delta(self) -> (i32, i32) {
        match self {
            Self::N => (0, -1),
            Self::E => (1, 0),
            Self::S => (0, 1),
            Self::W => (-1, 0),
        }
    }
}

/// A map cell position. Column `x` and row `y` start at 0 in the top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cell {
    /// The column.
    pub x: u8,
    /// The row.
    pub y: u8,
}

impl Cell {
    /// A cell at column `x` and row `y`.
    #[must_use]
    pub const fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }

    /// The neighbour one step in `dir`, or `None` when it is off the `u8` range.
    #[must_use]
    pub fn step(self, dir: Facing) -> Option<Cell> {
        let (dx, dy) = dir.delta();
        let x = u8::try_from(i32::from(self.x) + dx).ok()?;
        let y = u8::try_from(i32::from(self.y) + dy).ok()?;

        Some(Cell { x, y })
    }
}

/// A position and direction on a level, such as the start of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// The id of the level.
    pub level: String,
    /// The column.
    pub x: u8,
    /// The row.
    pub y: u8,
    /// The direction the hero faces.
    pub face: Facing,
}

impl Start {
    /// The cell of this position.
    #[must_use]
    pub fn cell(&self) -> Cell {
        Cell::new(self.x, self.y)
    }
}

/// An id that starts with the letters of `base` and that `taken` does not hold: `base`
/// without its trailing digits, then 1, 2, … The search ends after `taken.len() + 1` tries.
#[must_use]
pub fn free_id<'a>(base: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    let taken: std::collections::BTreeSet<&str> = taken.into_iter().collect();
    let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
    (1..=taken.len() + 1)
        .map(|n| format!("{stem}{n}"))
        .find(|id| !taken.contains(id.as_str()))
        .unwrap_or_else(|| stem.to_owned())
}

impl Project {
    /// What uses the palette `id`: level ids, `title` and `HUD`.
    #[must_use]
    pub fn palette_users(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .levels
            .iter()
            .filter(|l| l.palette == id)
            .map(|l| l.id.clone())
            .collect();
        if self.title.palette == id {
            out.push("title".into());
        }

        if self.hud_palette == id {
            out.push("HUD".into());
        }

        out
    }

    /// The ids of the levels that use the texture set `id`.
    #[must_use]
    pub fn theme_users(&self, id: &str) -> Vec<String> {
        self.levels
            .iter()
            .filter(|l| l.theme == id)
            .map(|l| l.id.clone())
            .collect()
    }

    /// Rename the palette `old` to `new`, with every reference: levels, title and HUD.
    pub fn rename_palette(&mut self, old: &str, new: &str) {
        for p in self.palettes.iter_mut().filter(|p| p.id == old) {
            new.clone_into(&mut p.id);
        }

        for l in self.levels.iter_mut().filter(|l| l.palette == old) {
            new.clone_into(&mut l.palette);
        }

        if self.title.palette == old {
            new.clone_into(&mut self.title.palette);
        }

        if self.hud_palette == old {
            new.clone_into(&mut self.hud_palette);
        }
    }

    /// Rename the texture set `old` to `new`, with the levels that use it.
    pub fn rename_theme(&mut self, old: &str, new: &str) {
        for t in self.themes.iter_mut().filter(|t| t.id == old) {
            new.clone_into(&mut t.id);
        }

        for l in self.levels.iter_mut().filter(|l| l.theme == old) {
            new.clone_into(&mut l.theme);
        }
    }

    /// How many map cells of the levels with the texture set `theme` hold `ch`.
    #[must_use]
    pub fn char_use(&self, theme: &str, ch: char) -> usize {
        self.levels
            .iter()
            .filter(|l| l.theme == theme)
            .flat_map(|l| &l.map)
            .map(|row| row.chars().filter(|&c| c == ch).count())
            .sum()
    }

    /// Replace the map character `old` with `new` on every level with the texture set
    /// `theme`, and in the set's "opened doors become" cell.
    pub fn replace_char(&mut self, theme: &str, old: char, new: char) {
        for l in self.levels.iter_mut().filter(|l| l.theme == theme) {
            for row in &mut l.map {
                *row = row.replace(old, new.encode_utf8(&mut [0; 4]));
            }
        }

        for t in self
            .themes
            .iter_mut()
            .filter(|t| t.id == theme && t.open_as == old)
        {
            t.open_as = new;
        }
    }

    /// The level with the id `id`.
    #[must_use]
    pub fn level(&self, id: &str) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == id)
    }

    /// The index of the level with the id `id`.
    #[must_use]
    pub fn level_index(&self, id: &str) -> Option<usize> {
        self.levels.iter().position(|l| l.id == id)
    }

    /// The texture set with the id `id`.
    #[must_use]
    pub fn theme(&self, id: &str) -> Option<&Theme> {
        self.themes.iter().find(|t| t.id == id)
    }

    /// The palette with the id `id`.
    #[must_use]
    pub fn palette(&self, id: &str) -> Option<&Palette> {
        self.palettes.iter().find(|p| p.id == id)
    }

    /// The consumable with the id `id`.
    #[must_use]
    pub fn consumable(&self, id: &str) -> Option<&Consumable> {
        self.consumables.iter().find(|c| c.id == id)
    }

    /// The sprite size class with the id `id`.
    #[must_use]
    pub fn size(&self, id: &str) -> Option<&SpriteSize> {
        self.sizes.iter().find(|s| s.id == id)
    }

    /// The monster, prop, person or scenery with the id `id`.
    #[must_use]
    pub fn kind(&self, id: &str) -> Option<KindRef<'_>> {
        if let Some(m) = self.monsters.iter().find(|m| m.id == id) {
            return Some(KindRef::Monster(m));
        }

        if let Some(p) = self.props.iter().find(|p| p.id == id) {
            return Some(KindRef::Prop(p));
        }

        if let Some(n) = self.npcs.iter().find(|n| n.id == id) {
            return Some(KindRef::Npc(n));
        }

        self.decor.iter().find(|d| d.id == id).map(KindRef::Decor)
    }

    /// Visit every script action of every level event and every person's talk.
    ///
    /// `visit` receives the action and a short label of the script that holds it.
    pub fn walk_scripts<'a>(&'a self, mut visit: impl FnMut(&'a crate::script::Action, &str)) {
        for npc in &self.npcs {
            let label = format!("person {}", npc.id);
            crate::script::walk(&npc.talk, |a| visit(a, &label));
        }

        for level in &self.levels {
            for event in &level.events {
                let label = format!("{} event {},{}", level.id, event.at.x, event.at.y);
                crate::script::walk(&event.actions, |a| visit(a, &label));
            }
        }
    }
}
