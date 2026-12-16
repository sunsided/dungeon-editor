//! Import of projects from the upstream browser editor (`md-dungeon-project` JSON).
//!
//! Most parts have the same shape as the [`crate::model`] types and deserialize directly.
//! Positional arrays (events, objects, scenery, script actions, the start position) become
//! named structs and enums. Genesis-only data (FM instrument registers, PCM channels) is
//! dropped.

use serde::Deserialize;
use serde_json::Value;

use crate::model::{
    Cell, Consumable, Decor, Event, FORMAT_VERSION, Facing, Font, Gear, Hero, Hud, Instrument,
    Level, Limits, Loot, Monster, MusicRoles, Npc, Palette, Pixels, Placed, Project, Prop, Scenery,
    Shop, Song, Sound, Spell, SpriteSize, Start, Texts, Theme, Title, TitleMode,
};
use crate::script::{Action, Cond};

/// The maximum nesting depth of an imported script.
const MAX_SCRIPT_DEPTH: usize = 32;

/// An error while importing an upstream project.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The text is not JSON, or a part has the wrong shape.
    #[error("not an upstream project: {0}")]
    Json(#[from] serde_json::Error),
    /// A script action or condition has the wrong shape.
    #[error("{at}: {msg}")]
    Script {
        /// Where the script is, such as `KEEP event 1,3`.
        at: String,
        /// What is wrong.
        msg: String,
    },
}

/// The upstream project file.
#[derive(Deserialize)]
struct RawProject {
    /// Texture sets.
    themes: Vec<Theme>,
    /// Sprite size classes.
    sizes: Vec<SpriteSize>,
    /// Monsters.
    monsters: Vec<RawMonster>,
    /// Props.
    props: Vec<Prop>,
    /// People.
    npcs: Vec<RawNpc>,
    /// Scenery kinds.
    decor: Vec<Decor>,
    /// Weapons.
    weapons: Vec<Gear>,
    /// Armours.
    armors: Vec<Gear>,
    /// Consumables.
    consumables: Vec<Consumable>,
    /// Loot.
    loot: Loot,
    /// The hero.
    player: Hero,
    /// Levels.
    levels: Vec<RawLevel>,
    /// The start as `[level, x, y, face]`.
    start: (String, u8, u8, u8),
    /// Fixed texts.
    text: Texts,
    /// Sound effects.
    sounds: Vec<RawSound>,
    /// FM instruments; only the ids are kept.
    instruments: Vec<RawInstrument>,
    /// Songs.
    songs: Vec<Song>,
    /// Music roles.
    music: MusicRoles,
    /// Screen layouts.
    screens: String,
    /// Palettes.
    palettes: Vec<Palette>,
    /// The HUD palette id.
    hud_palette: String,
    /// The font.
    font: Font,
    /// The HUD tiles.
    hud: Hud,
    /// The title.
    title: RawTitle,
}

/// An upstream monster: the two sprites are one array.
#[derive(Deserialize)]
struct RawMonster {
    /// The monster id.
    id: String,
    /// The name.
    name: String,
    /// The plural name.
    plural: String,
    /// The group text.
    group: String,
    /// The attack text.
    attack: String,
    /// The death text.
    death: String,
    /// Hit points.
    hp: u8,
    /// Attack.
    atk: u8,
    /// Defence.
    df: u8,
    /// Experience.
    xp: u8,
    /// Gold.
    gold: u8,
    /// Flee chance in percent.
    run: u8,
    /// Size class id.
    size: String,
    /// Boss flag.
    boss: bool,
    /// Fire weakness.
    fire_weak: bool,
    /// Special attack.
    spell: Option<Spell>,
    /// Idle and attack sprites.
    sprite: (Pixels, Pixels),
}

/// An upstream person: the talk script is positional arrays.
#[derive(Deserialize)]
struct RawNpc {
    /// The person id.
    id: String,
    /// The name.
    name: String,
    /// Size class id.
    size: String,
    /// The sprite.
    sprite: Pixels,
    /// The talk script.
    talk: Vec<Value>,
}

/// An upstream level: events, objects and scenery are positional arrays.
#[derive(Deserialize)]
struct RawLevel {
    /// The level id.
    id: String,
    /// The name.
    name: String,
    /// Texture set id.
    theme: String,
    /// Song id.
    music: String,
    /// Palette id.
    palette: String,
    /// The map rows.
    map: Vec<String>,
    /// The events.
    events: Vec<RawEvent>,
    /// Objects as `[kind, x, y, count]`.
    objects: Vec<(String, u8, u8, u8)>,
    /// Scenery as `[kind, x, y]`.
    decor: Vec<(String, u8, u8)>,
    /// The shop.
    shop: Option<Shop>,
}

/// An upstream event.
#[derive(Deserialize)]
struct RawEvent {
    /// The cell as `[x, y]`.
    at: (u8, u8),
    /// Runs only once.
    once: bool,
    /// The script.
    #[serde(rename = "do")]
    actions: Vec<Value>,
}

/// An upstream sound: the PCM channel is Genesis-only and is dropped.
#[derive(Deserialize)]
struct RawSound {
    /// The sound id.
    id: String,
    /// The priority.
    priority: u8,
    /// Base64 signed 8-bit PCM at 13,300 Hz.
    pcm: String,
}

/// An upstream FM instrument; only the id is kept.
#[derive(Deserialize)]
struct RawInstrument {
    /// The instrument id.
    id: String,
}

/// The upstream title: the cell is an array.
#[derive(Deserialize)]
struct RawTitle {
    /// The title mode.
    mode: TitleMode,
    /// The palette id.
    palette: String,
    /// The cell as `[x, y]`.
    at: (u8, u8),
    /// The title image.
    image: Option<Pixels>,
    /// The title picture.
    picture: Option<Pixels>,
}

/// Import an upstream project from its JSON text.
///
/// # Errors
///
/// Returns [`ImportError::Json`] when the text is not an upstream project, and
/// [`ImportError::Script`] when a script action or condition has the wrong shape.
pub fn import_upstream_json(text: &str) -> Result<Project, ImportError> {
    let raw: RawProject = serde_json::from_str(text)?;
    let npcs = raw
        .npcs
        .into_iter()
        .map(convert_npc)
        .collect::<Result<_, _>>()?;
    let levels = raw
        .levels
        .into_iter()
        .map(convert_level)
        .collect::<Result<_, _>>()?;

    Ok(Project {
        version: FORMAT_VERSION,
        limits: Limits::default(),
        themes: raw.themes,
        sizes: raw.sizes,
        monsters: raw.monsters.into_iter().map(convert_monster).collect(),
        props: raw.props,
        npcs,
        decor: raw.decor,
        weapons: raw.weapons,
        armors: raw.armors,
        consumables: raw.consumables,
        loot: raw.loot,
        player: raw.player,
        levels,
        start: Start {
            level: raw.start.0,
            x: raw.start.1,
            y: raw.start.2,
            face: Facing::from_index(raw.start.3),
        },
        text: raw.text,
        sounds: raw.sounds.into_iter().map(convert_sound).collect(),
        instruments: raw
            .instruments
            .into_iter()
            .map(convert_instrument)
            .collect(),
        songs: raw.songs,
        music: raw.music,
        screens: raw.screens,
        palettes: raw.palettes,
        hud_palette: raw.hud_palette,
        font: raw.font,
        hud: raw.hud,
        title: Title {
            mode: raw.title.mode,
            palette: raw.title.palette,
            at: Cell::new(raw.title.at.0, raw.title.at.1),
            image: raw.title.image,
            picture: raw.title.picture,
        },
    })
}

/// Convert an upstream monster.
fn convert_monster(m: RawMonster) -> Monster {
    Monster {
        id: m.id,
        name: m.name,
        plural: m.plural,
        group: m.group,
        attack: m.attack,
        death: m.death,
        hp: m.hp,
        atk: m.atk,
        df: m.df,
        xp: m.xp,
        gold: m.gold,
        run: m.run,
        size: m.size,
        boss: m.boss,
        fire_weak: m.fire_weak,
        spell: m.spell,
        idle: m.sprite.0,
        strike: m.sprite.1,
    }
}

/// Convert an upstream person and its talk script.
fn convert_npc(n: RawNpc) -> Result<Npc, ImportError> {
    let at = format!("person {}", n.id);
    let talk = parse_actions(&n.talk, &at, 0)?;

    Ok(Npc {
        id: n.id,
        name: n.name,
        size: n.size,
        sprite: n.sprite,
        talk,
    })
}

/// Convert an upstream level.
fn convert_level(l: RawLevel) -> Result<Level, ImportError> {
    let events = l
        .events
        .into_iter()
        .map(|e| {
            let at = format!("{} event {},{}", l.id, e.at.0, e.at.1);
            Ok(Event {
                at: Cell::new(e.at.0, e.at.1),
                once: e.once,
                actions: parse_actions(&e.actions, &at, 0)?,
            })
        })
        .collect::<Result<_, ImportError>>()?;
    let objects = l
        .objects
        .into_iter()
        .map(|(kind, x, y, count)| Placed { kind, x, y, count })
        .collect();
    let decor = l
        .decor
        .into_iter()
        .map(|(kind, x, y)| Scenery { kind, x, y })
        .collect();

    Ok(Level {
        id: l.id,
        name: l.name,
        theme: l.theme,
        music: l.music,
        palette: l.palette,
        map: l.map,
        events,
        objects,
        decor,
        shop: l.shop,
    })
}

/// Convert an upstream sound.
fn convert_sound(s: RawSound) -> Sound {
    Sound {
        synth: None,
        id: s.id,
        priority: s.priority,
        rate: Sound::UPSTREAM_RATE,
        pcm: s.pcm,
    }
}

/// Convert an upstream FM instrument to a synth preset: a bass preset for ids that name a
/// bass, a lead preset for all others.
fn convert_instrument(i: RawInstrument) -> Instrument {
    let preset = if i.id.contains("BASS") {
        "C64 Bass"
    } else {
        "PWM Lead"
    };

    Instrument {
        id: i.id,
        preset: preset.to_owned(),
    }
}

/// Parse a list of positional actions.
fn parse_actions(list: &[Value], at: &str, depth: usize) -> Result<Vec<Action>, ImportError> {
    if depth > MAX_SCRIPT_DEPTH {
        return Err(script_error(at, "the script nests too deep"));
    }

    list.iter().map(|v| parse_action(v, at, depth)).collect()
}

/// A positional array and the reader of its parts.
struct Args<'a> {
    /// The array.
    items: &'a [Value],
    /// Where the script is, for errors.
    at: &'a str,
}

impl Args<'_> {
    /// The string at `i`.
    fn str(&self, i: usize) -> Result<String, ImportError> {
        self.items
            .get(i)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| self.bad(i, "a text"))
    }

    /// The integer at `i`, which must fit `T`.
    fn int<T: TryFrom<u64>>(&self, i: usize) -> Result<T, ImportError> {
        self.items
            .get(i)
            .and_then(Value::as_u64)
            .and_then(|n| T::try_from(n).ok())
            .ok_or_else(|| self.bad(i, "a number in range"))
    }

    /// The facing at `i`, from its upstream number.
    fn face(&self, i: usize) -> Result<Facing, ImportError> {
        self.int::<u8>(i).map(Facing::from_index)
    }

    /// The nested action list at `i`; a missing list is empty.
    fn list(&self, i: usize, depth: usize) -> Result<Vec<Action>, ImportError> {
        match self.items.get(i) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(a)) => parse_actions(a, self.at, depth + 1),
            Some(_) => Err(self.bad(i, "a list of actions")),
        }
    }

    /// An error for a part at `i` that is not `what`.
    fn bad(&self, i: usize, what: &str) -> ImportError {
        let name = self.items.first().and_then(Value::as_str).unwrap_or("?");
        script_error(self.at, &format!("{name}: part {i} must be {what}"))
    }
}

/// Parse one positional action, such as `["STAIRS", "CRYPT", 14, 14, 0]`.
fn parse_action(v: &Value, at: &str, depth: usize) -> Result<Action, ImportError> {
    let items = v
        .as_array()
        .ok_or_else(|| script_error(at, "an action must be a list"))?;
    let a = Args { items, at };
    let op = a.str(0)?;

    Ok(match op.as_str() {
        "SAY" => Action::Say(a.str(1)?),
        "MSG" => Action::Msg(a.str(1)?),
        "SET" => Action::Set(a.str(1)?),
        "CLEAR" => Action::Clear(a.str(1)?),
        "SOUND" => Action::Sound(a.str(1)?),
        "KEYS" => Action::Keys(a.int(1)?),
        "GOLD" => Action::Gold(a.int(1)?),
        "PAY" => Action::Pay(a.int(1)?),
        "HEAL" => Action::Heal,
        "SHOP" => Action::Shop,
        "TAKE" => Action::Take,
        "WIN" => Action::Win,
        "ITEM" => Action::Item {
            id: a.str(1)?,
            count: a.int(2)?,
        },
        "TAKEITEM" => Action::TakeItem {
            id: a.str(1)?,
            count: a.int(2)?,
        },
        "OPEN" => Action::Open {
            x: a.int(1)?,
            y: a.int(2)?,
        },
        "TELE" => Action::Tele {
            x: a.int(1)?,
            y: a.int(2)?,
            face: a.face(3)?,
        },
        "STAIRS" => Action::Stairs {
            level: a.str(1)?,
            x: a.int(2)?,
            y: a.int(3)?,
            face: a.face(4)?,
        },
        "ASK" => Action::Ask {
            question: a.str(1)?,
            yes: a.list(2, depth)?,
            no: a.list(3, depth)?,
        },
        "IF" => Action::If {
            cond: parse_cond(items.get(1).unwrap_or(&Value::Null), at, 0)?,
            then: a.list(2, depth)?,
            otherwise: a.list(3, depth)?,
        },
        other => return Err(script_error(at, &format!("unknown action {other}"))),
    })
}

/// Parse a positional condition, such as `["NOT", ["FLAG", "MET"]]`.
fn parse_cond(v: &Value, at: &str, depth: usize) -> Result<Cond, ImportError> {
    if depth > MAX_SCRIPT_DEPTH {
        return Err(script_error(at, "the condition nests too deep"));
    }

    let items = v
        .as_array()
        .ok_or_else(|| script_error(at, "IF needs a condition"))?;
    let a = Args { items, at };
    let kind = a.str(0)?;

    Ok(match kind.as_str() {
        "FLAG" => Cond::Flag(a.str(1)?),
        "KEYS" => Cond::Keys(a.int(1)?),
        "GOLD" => Cond::Gold(a.int(1)?),
        "ITEM" => Cond::Item {
            id: a.str(1)?,
            count: a.int(items.len().saturating_sub(1))?,
        },
        "NOT" => Cond::Not(Box::new(parse_cond(
            items.get(1).unwrap_or(&Value::Null),
            at,
            depth + 1,
        )?)),
        other => return Err(script_error(at, &format!("unknown condition {other}"))),
    })
}

/// A script error at `at`.
fn script_error(at: &str, msg: &str) -> ImportError {
    ImportError::Script {
        at: at.to_owned(),
        msg: msg.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Positional actions become the matching enum variants.
    #[test]
    fn parses_positional_actions() {
        let v: Value = serde_json::from_str(
            r#"[["IF", ["NOT", ["FLAG", "MET"]], [["SET", "MET"]]],
                ["STAIRS", "CRYPT", 14, 13, 2],
                ["ITEM", "POTION", 2]]"#,
        )
        .expect("valid JSON");
        let list = v.as_array().expect("an array");
        let acts = parse_actions(list, "test", 0).expect("valid actions");

        assert_eq!(
            acts[0],
            Action::If {
                cond: Cond::Not(Box::new(Cond::Flag("MET".into()))),
                then: vec![Action::Set("MET".into())],
                otherwise: vec![],
            }
        );
        assert_eq!(
            acts[1],
            Action::Stairs {
                level: "CRYPT".into(),
                x: 14,
                y: 13,
                face: Facing::S
            }
        );
        assert_eq!(
            acts[2],
            Action::Item {
                id: "POTION".into(),
                count: 2
            }
        );
    }

    /// An unknown action and a bad argument are errors, not panics.
    #[test]
    fn rejects_bad_actions() {
        for bad in [r#"["DANCE"]"#, r#"["GOLD", -3]"#, r#"["TELE", 1]"#, "7"] {
            let v: Value = serde_json::from_str(bad).expect("valid JSON");
            assert!(parse_action(&v, "test", 0).is_err(), "{bad} must fail");
        }
    }
}
