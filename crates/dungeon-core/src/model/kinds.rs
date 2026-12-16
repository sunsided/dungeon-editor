//! Object kinds: monsters, props, people and scenery, and their sprite sizes.

use serde::{Deserialize, Serialize};

use super::Pixels;
use crate::script::Action;

/// A sprite size class: how tall a sprite shows and how high it floats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteSize {
    /// The size id, such as `standing`.
    pub id: String,
    /// The height as a part of the wall height, above 0 and up to 2.
    pub height: f32,
    /// The lift above the floor as a part of the wall height, -1 to 1.
    pub lift: f32,
}

/// A monster kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Monster {
    /// The monster id.
    pub id: String,
    /// The name of one monster, up to 14 characters.
    pub name: String,
    /// The name of more than one monster.
    pub plural: String,
    /// The text before the count of a group, such as `A PACK OF`.
    pub group: String,
    /// The text when the monster attacks.
    pub attack: String,
    /// The text after the name when the monster dies, such as ` CRUMBLES!`.
    pub death: String,
    /// Hit points, 1 to 255.
    pub hp: u8,
    /// Attack, 0 to 255.
    pub atk: u8,
    /// Defence, 0 to 255.
    pub df: u8,
    /// Experience for a kill, 0 to 255.
    pub xp: u8,
    /// Gold for a kill, 0 to 255.
    pub gold: u8,
    /// The chance in percent that the hero can flee.
    pub run: u8,
    /// The id of the sprite size class.
    pub size: String,
    /// A boss plays the boss music and cannot be fled from.
    pub boss: bool,
    /// Fire does double damage.
    pub fire_weak: bool,
    /// A special attack, if any.
    pub spell: Option<Spell>,
    /// The idle sprite.
    pub idle: Pixels,
    /// The attack sprite.
    pub strike: Pixels,
}

/// A special attack of a monster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spell {
    /// The monster uses the attack every this many turns, 1 to 255.
    pub every: u8,
    /// The base damage.
    pub dmg: u8,
    /// The random extra damage: 0 to `rnd - 1` is added. At least 1.
    pub rnd: u8,
    /// How much of the hero's armour counts against the attack.
    pub armor: SpellArmor,
    /// The text between the monster name and the damage, such as `SPITS ACID|FOR`.
    pub text: String,
}

/// How much armour counts against a special attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpellArmor {
    /// All of the defence counts.
    Full,
    /// Half of the defence counts.
    Half,
    /// The defence does not count.
    None,
}

/// A prop: an object such as a chest, a key or a merchant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prop {
    /// The prop id.
    pub id: String,
    /// The id of the sprite size class.
    pub size: String,
    /// The prop blocks its cell.
    pub blocks: bool,
    /// The prop is a merchant: touching it opens the level's shop.
    pub shop: bool,
    /// The message when the hero walks into it.
    pub bump: Option<String>,
    /// The sprite.
    pub sprite: Pixels,
}

/// A person the hero can talk to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Npc {
    /// The person id.
    pub id: String,
    /// The display name, up to 14 characters.
    pub name: String,
    /// The id of the sprite size class.
    pub size: String,
    /// The sprite.
    pub sprite: Pixels,
    /// The script that runs when the hero talks to the person.
    pub talk: Vec<Action>,
}

/// A scenery kind: a sprite that decorates a cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decor {
    /// The scenery id.
    pub id: String,
    /// The id of the sprite size class.
    pub size: String,
    /// The scenery blocks its cell.
    pub blocks: bool,
    /// The message when the hero walks into it.
    pub bump: Option<String>,
    /// The sprite.
    pub sprite: Pixels,
}

/// A reference to an object kind of any type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KindRef<'a> {
    /// A monster.
    Monster(&'a Monster),
    /// A prop.
    Prop(&'a Prop),
    /// A person.
    Npc(&'a Npc),
    /// A scenery kind.
    Decor(&'a Decor),
}

impl<'a> KindRef<'a> {
    /// The id of the kind.
    #[must_use]
    pub fn id(self) -> &'a str {
        match self {
            Self::Monster(k) => &k.id,
            Self::Prop(k) => &k.id,
            Self::Npc(k) => &k.id,
            Self::Decor(k) => &k.id,
        }
    }

    /// The id of the kind's sprite size class.
    #[must_use]
    pub fn size(self) -> &'a str {
        match self {
            Self::Monster(k) => &k.size,
            Self::Prop(k) => &k.size,
            Self::Npc(k) => &k.size,
            Self::Decor(k) => &k.size,
        }
    }

    /// The sprite to show on the map. For a monster, the idle sprite.
    #[must_use]
    pub fn sprite(self) -> &'a Pixels {
        match self {
            Self::Monster(k) => &k.idle,
            Self::Prop(k) => &k.sprite,
            Self::Npc(k) => &k.sprite,
            Self::Decor(k) => &k.sprite,
        }
    }

    /// Whether the kind blocks its cell. People always block.
    #[must_use]
    pub fn blocks(self) -> bool {
        match self {
            Self::Monster(_) => false,
            Self::Prop(k) => k.blocks,
            Self::Npc(_) => true,
            Self::Decor(k) => k.blocks,
        }
    }

    /// The editor tab that edits this kind.
    #[must_use]
    pub fn tab(self) -> &'static str {
        match self {
            Self::Monster(_) => "monsters",
            Self::Prop(_) => "props",
            Self::Npc(_) => "npcs",
            Self::Decor(_) => "decor",
        }
    }
}
