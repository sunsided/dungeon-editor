//! Items and the hero's stats.

use serde::{Deserialize, Serialize};

/// A weapon or an armour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gear {
    /// The name, up to 12 characters.
    pub name: String,
    /// The attack bonus of a weapon, or the defence bonus of an armour.
    pub bonus: u8,
    /// The shop price in gold.
    pub price: u16,
}

/// A consumable item, such as a potion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consumable {
    /// The item id, which is also its display name. Up to 12 characters.
    pub id: String,
    /// The 3-character label in the HUD.
    pub hud: String,
    /// The HP that the item restores, 0 to 99.
    pub hp: u8,
    /// The MP that the item restores, 0 to 99.
    pub mp: u8,
    /// The shop price in gold.
    pub price: u16,
    /// The count that the hero starts with, 0 to 99.
    pub start: u8,
    /// The id of the sound effect when the hero uses the item.
    pub sound: String,
    /// The message when the hero uses the item.
    #[serde(rename = "use")]
    pub use_text: String,
}

/// The item that monsters drop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loot {
    /// The consumable id.
    pub item: String,
    /// The drop chance is 1 in this number, 1 to 255.
    pub one_in: u8,
}

/// The hero's start stats and level-up rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hero {
    /// Start HP, 1 to 99.
    pub hp: u8,
    /// Start MP, 1 to 99.
    pub mp: u8,
    /// Start attack, 1 to 99.
    pub atk: u8,
    /// Start defence, 1 to 99.
    pub df: u8,
    /// Start keys, 0 to 9.
    pub keys: u8,
    /// The gains of each level-up.
    pub per_level: Gains,
    /// The experience for each level-up. Rising values, 1 to 9999.
    pub next_xp: Vec<u16>,
    /// The HEAL spell.
    pub heal: SpellCost,
    /// The FIRE spell.
    pub fire: SpellCost,
}

/// The stat gains of one level-up, 0 to 99 each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gains {
    /// The HP gain.
    pub hp: u8,
    /// The MP gain.
    pub mp: u8,
    /// The attack gain.
    pub atk: u8,
    /// The defence gain.
    pub df: u8,
}

/// The cost and power of a hero spell, 0 to 99 each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCost {
    /// The MP cost.
    pub mp: u8,
    /// The base power.
    pub base: u8,
    /// The power gain for each hero level.
    pub per_level: u8,
}
