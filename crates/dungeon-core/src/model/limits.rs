//! Content limits.

use serde::{Deserialize, Serialize};

/// Content limits of a project.
///
/// The defaults are the limits of the original Genesis engine. A game for game-toolkit can
/// raise them. The validator and the editor read all limits from here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// The width and height of every level map, in cells.
    pub map_size: u8,
    /// The width and height of a wall texture, in pixels.
    pub wall_tex: u16,
    /// The width and height of a floor or ceiling texture, in pixels.
    pub flat_tex: u16,
    /// The width of a sky texture, in pixels.
    pub sky_w: u16,
    /// The height of a sky texture, in pixels.
    pub sky_h: u16,
    /// The width and height of a sprite, in pixels.
    pub sprite: u16,
    /// The number of bits per colour channel of a palette entry.
    pub color_bits: u8,
    /// The maximum number of levels.
    pub levels: u16,
    /// The maximum number of texture sets.
    pub themes: u16,
    /// The maximum number of monsters, props, people and scenery kinds together.
    pub kinds: u16,
    /// The maximum number of monster kinds.
    pub monsters: u16,
    /// The maximum number of objects in the game.
    pub objects: u16,
    /// The maximum number of objects on one level.
    pub objects_per_level: u16,
    /// The maximum number of events in the game.
    pub events: u16,
    /// The maximum number of scenery pieces in the game.
    pub decor: u16,
    /// The maximum number of different quest flags.
    pub flags: u16,
    /// The maximum number of weapons.
    pub weapons: u16,
    /// The maximum number of armours.
    pub armors: u16,
    /// The maximum number of consumable kinds.
    pub consumables: u16,
    /// The maximum number of sound effects.
    pub sfx: u16,
    /// The maximum number of songs.
    pub songs: u16,
    /// The maximum number of palettes.
    pub palettes: u16,
    /// The maximum number of sprite size classes.
    pub sizes: u16,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            map_size: 32,
            wall_tex: 64,
            flat_tex: 32,
            sky_w: 128,
            sky_h: 48,
            sprite: 64,
            color_bits: 3,
            levels: 12,
            themes: 12,
            kinds: 96,
            monsters: 32,
            objects: 160,
            objects_per_level: 48,
            events: 255,
            decor: 255,
            flags: 32,
            weapons: 8,
            armors: 8,
            consumables: 3,
            sfx: 24,
            songs: 32,
            palettes: 8,
            sizes: 5,
        }
    }
}

impl Limits {
    /// The largest value of one palette colour channel.
    #[must_use]
    pub fn color_max(&self) -> u8 {
        u8::try_from((1u16 << self.color_bits.min(8)) - 1).unwrap_or(u8::MAX)
    }
}
