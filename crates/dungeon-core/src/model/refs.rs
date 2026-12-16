//! References between project parts: where kinds, items and quest flags are used, and
//! renames that keep every reference.

use std::collections::BTreeMap;

use super::{Cell, Project};
use crate::script::{Action, Cond, walk, walk_mut};

/// Where a script lives.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScriptAt {
    /// The talk script of the person with this id.
    Npc(String),
    /// The event on a cell of the level with this index.
    Event(usize, Cell),
}

/// The scripts that set or clear a quest flag, and the scripts that test it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlagUse {
    /// The scripts with `SET` or `CLEAR` of the flag.
    pub set: Vec<ScriptAt>,
    /// The scripts with `IF` on the flag.
    pub test: Vec<ScriptAt>,
}

impl Project {
    /// Every script with its place: the talk scripts, then the events of all levels.
    pub fn scripts(&self) -> impl Iterator<Item = (ScriptAt, &[Action])> {
        let events = self.levels.iter().enumerate().flat_map(|(li, l)| {
            l.events
                .iter()
                .map(move |e| (ScriptAt::Event(li, e.at), e.actions.as_slice()))
        });
        let talks = self
            .npcs
            .iter()
            .map(|n| (ScriptAt::Npc(n.id.clone()), n.talk.as_slice()));
        talks.chain(events)
    }

    /// Visit every action of every script, to change it.
    pub fn for_each_action_mut(&mut self, mut visit: impl FnMut(&mut Action)) {
        for e in self.levels.iter_mut().flat_map(|l| &mut l.events) {
            walk_mut(&mut e.actions, &mut visit);
        }

        for n in &mut self.npcs {
            walk_mut(&mut n.talk, &mut visit);
        }
    }

    /// The ids of the levels where the monster, prop or person `id` stands, or where the
    /// scenery `id` is placed. A level shows once.
    #[must_use]
    pub fn kind_users(&self, id: &str) -> Vec<String> {
        self.levels
            .iter()
            .filter(|l| {
                l.objects.iter().any(|o| o.kind == id) || l.decor.iter().any(|d| d.kind == id)
            })
            .map(|l| l.id.clone())
            .collect()
    }

    /// Whether `id` is free for a new monster, prop, person or scenery kind.
    #[must_use]
    pub fn kind_id_free(&self, id: &str) -> bool {
        self.kind(id).is_none()
    }

    /// All kind ids: monsters, props, people and scenery.
    #[must_use]
    pub fn kind_ids(&self) -> Vec<&str> {
        let m = self.monsters.iter().map(|k| k.id.as_str());
        let p = self.props.iter().map(|k| k.id.as_str());
        let n = self.npcs.iter().map(|k| k.id.as_str());
        let d = self.decor.iter().map(|k| k.id.as_str());
        m.chain(p).chain(n).chain(d).collect()
    }

    /// Rename the kind `old` to `new` on every level that places it. The caller renames the
    /// kind itself.
    pub fn rename_kind_refs(&mut self, old: &str, new: &str) {
        for l in &mut self.levels {
            for o in l.objects.iter_mut().filter(|o| o.kind == old) {
                new.clone_into(&mut o.kind);
            }

            for d in l.decor.iter_mut().filter(|d| d.kind == old) {
                new.clone_into(&mut d.kind);
            }
        }
    }

    /// What uses the consumable `id`: scripts, shops and the loot, as text for the user.
    #[must_use]
    pub fn item_users(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (at, actions) in self.scripts() {
            let mut hit = false;
            walk(actions, |a| hit |= action_item(a) == Some(id));
            if hit {
                out.push(self.script_label(&at));
            }
        }

        for l in &self.levels {
            if l.shop
                .as_ref()
                .is_some_and(|s| s.goods.iter().any(|g| g == id))
            {
                out.push(format!("{} shop", l.id));
            }
        }

        if self.loot.item == id {
            out.push("battle loot".into());
        }

        out
    }

    /// Rename the consumable `old` to `new`, with every script, shop and the loot.
    pub fn rename_item(&mut self, old: &str, new: &str) {
        for c in self.consumables.iter_mut().filter(|c| c.id == old) {
            new.clone_into(&mut c.id);
        }

        self.for_each_action_mut(|a| rename_action_item(a, old, new));
        for g in self
            .levels
            .iter_mut()
            .filter_map(|l| l.shop.as_mut())
            .flat_map(|s| &mut s.goods)
        {
            if g == old {
                new.clone_into(g);
            }
        }

        if self.loot.item == old {
            new.clone_into(&mut self.loot.item);
        }
    }

    /// Every quest flag with the scripts that set, clear or test it, sorted by name.
    #[must_use]
    pub fn flag_uses(&self) -> BTreeMap<String, FlagUse> {
        let mut out: BTreeMap<String, FlagUse> = BTreeMap::new();
        for (at, actions) in self.scripts() {
            walk(actions, |a| {
                let (flag, set) = match a {
                    Action::Set(f) | Action::Clear(f) => (f, true),
                    Action::If { cond, .. } => match cond.base().0 {
                        Cond::Flag(f) => (f, false),
                        _ => return,
                    },
                    _ => return,
                };
                let u = out.entry(flag.clone()).or_default();
                let list = if set { &mut u.set } else { &mut u.test };
                if !list.contains(&at) {
                    list.push(at.clone());
                }
            });
        }

        out
    }

    /// What uses the sound `id`: scripts and consumables, as text for the user.
    #[must_use]
    pub fn sound_users(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (at, actions) in self.scripts() {
            let mut hit = false;
            walk(actions, |a| hit |= matches!(a, Action::Sound(s) if s == id));
            if hit {
                out.push(self.script_label(&at));
            }
        }

        let items = self.consumables.iter().filter(|c| c.sound == id);
        out.extend(items.map(|c| c.id.clone()));
        out
    }

    /// Rename the sound `old` to `new`, with every script and consumable.
    pub fn rename_sound(&mut self, old: &str, new: &str) {
        for s in self.sounds.iter_mut().filter(|s| s.id == old) {
            new.clone_into(&mut s.id);
        }

        self.for_each_action_mut(|a| {
            if let Action::Sound(s) = a
                && s == old
            {
                new.clone_into(s);
            }
        });
        for c in self.consumables.iter_mut().filter(|c| c.sound == old) {
            new.clone_into(&mut c.sound);
        }
    }

    /// What plays the song `id`: levels and music roles, as text for the user.
    #[must_use]
    pub fn song_users(&self, id: &str) -> Vec<String> {
        let levels = self
            .levels
            .iter()
            .filter(|l| l.music == id)
            .map(|l| l.id.clone());
        let roles = self.music.entries().into_iter().filter(|(_, s)| *s == id);
        levels
            .chain(roles.map(|(r, _)| format!("{} music", r.to_lowercase())))
            .collect()
    }

    /// Rename the song `old` to `new`, with every level and music role.
    pub fn rename_song(&mut self, old: &str, new: &str) {
        for s in self.songs.iter_mut().filter(|s| s.id == old) {
            new.clone_into(&mut s.id);
        }

        for l in self.levels.iter_mut().filter(|l| l.music == old) {
            new.clone_into(&mut l.music);
        }

        for (_, s) in self.music.entries_mut() {
            if s == old {
                new.clone_into(s);
            }
        }
    }

    /// The songs that use the instrument `id` for the lead or the bass.
    #[must_use]
    pub fn instrument_users(&self, id: &str) -> Vec<String> {
        let users = self
            .songs
            .iter()
            .filter(|s| s.lead == id || s.bass_inst == id);
        users.map(|s| s.id.clone()).collect()
    }

    /// Rename the instrument `old` to `new`, with every song.
    pub fn rename_instrument(&mut self, old: &str, new: &str) {
        for i in self.instruments.iter_mut().filter(|i| i.id == old) {
            new.clone_into(&mut i.id);
        }

        for s in &mut self.songs {
            for slot in [&mut s.lead, &mut s.bass_inst] {
                if slot == old {
                    new.clone_into(slot);
                }
            }
        }
    }

    /// Rename the quest flag `old` to `new` in every script.
    pub fn rename_flag(&mut self, old: &str, new: &str) {
        self.for_each_action_mut(|a| match a {
            Action::Set(f) | Action::Clear(f) if f == old => new.clone_into(f),
            Action::If { cond, .. } => {
                if let Cond::Flag(f) = cond.base_mut()
                    && f == old
                {
                    new.clone_into(f);
                }
            }
            _ => {}
        });
    }

    /// A short label of a script place, such as `KEEP event 3,4` or `person GUARD`.
    #[must_use]
    pub fn script_label(&self, at: &ScriptAt) -> String {
        match at {
            ScriptAt::Npc(id) => format!("person {id}"),
            ScriptAt::Event(li, c) => {
                let level = self.levels.get(*li).map_or("?", |l| l.id.as_str());
                format!("{level} event {},{}", c.x, c.y)
            }
        }
    }
}

/// The consumable id that an action or its condition names, if any.
fn action_item(a: &Action) -> Option<&str> {
    match a {
        Action::Item { id, .. } | Action::TakeItem { id, .. } => Some(id),
        Action::If { cond, .. } => match cond.base().0 {
            Cond::Item { id, .. } => Some(id),
            _ => None,
        },
        _ => None,
    }
}

/// Rename the consumable `old` to `new` in one action and its condition.
fn rename_action_item(a: &mut Action, old: &str, new: &str) {
    match a {
        Action::Item { id, .. } | Action::TakeItem { id, .. } if id == old => new.clone_into(id),
        Action::If { cond, .. } => {
            if let Cond::Item { id, .. } = cond.base_mut()
                && id == old
            {
                new.clone_into(id);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use crate::io::import_upstream_json;

    /// The sample project.
    fn sample() -> crate::model::Project {
        import_upstream_json(include_str!("../../../../tests/fixtures/default.json"))
            .expect("the sample imports")
    }

    /// Renaming an item reaches scripts, shops and the loot, and the result validates.
    #[test]
    fn rename_item_everywhere() {
        let mut p = sample();
        let old = p.consumables[0].id.clone();
        assert_ne!(p.item_users(&old).len(), 0);
        p.rename_item(&old, "TONIC");
        assert_eq!(p.item_users(&old).len(), 0);
        assert_ne!(p.item_users("TONIC").len(), 0);
        assert_eq!(crate::validate::validate(&p).len(), 0);
    }

    /// Renaming a flag keeps every set and test, and the sample has flags that are set and
    /// tested.
    #[test]
    fn rename_flag_everywhere() {
        let mut p = sample();
        let uses = p.flag_uses();
        let (flag, u) = uses
            .iter()
            .find(|(_, u)| !u.set.is_empty() && !u.test.is_empty())
            .expect("a used flag");
        let (flag, u) = (flag.clone(), u.clone());
        p.rename_flag(&flag, "NEW_FLAG");
        let after = p.flag_uses();
        assert!(!after.contains_key(&flag));
        assert_eq!(after.get("NEW_FLAG"), Some(&u));
    }

    /// Item and flag tests inside the branches of a question are renamed too.
    #[test]
    fn rename_inside_ask() {
        use crate::script::{Action, Cond};

        let mut p = sample();
        let item = p.consumables[0].id.clone();
        let test = |cond| Action::If {
            cond,
            then: vec![],
            otherwise: vec![],
        };
        p.npcs[0].talk = vec![Action::Ask {
            question: "?".into(),
            yes: vec![test(Cond::Item {
                id: item.clone(),
                count: 1,
            })],
            no: vec![test(Cond::Flag("OLD_FLAG".into()))],
        }];
        p.rename_item(&item, "NEWITEM");
        p.rename_flag("OLD_FLAG", "NEW_FLAG");

        let Action::Ask { yes, no, .. } = &p.npcs[0].talk[0] else {
            panic!("the talk starts with the question");
        };
        assert!(
            matches!(&yes[0], Action::If { cond: Cond::Item { id, .. }, .. } if id == "NEWITEM")
        );
        assert!(matches!(&no[0], Action::If { cond: Cond::Flag(f), .. } if f == "NEW_FLAG"));
    }

    /// Renaming a kind moves every placement.
    #[test]
    fn rename_kind_refs() {
        let mut p = sample();
        let id = p.monsters[0].id.clone();
        let users = p.kind_users(&id);
        assert_ne!(users.len(), 0);
        p.rename_kind_refs(&id, "BEAST");
        p.monsters[0].id = "BEAST".into();
        assert_eq!(p.kind_users("BEAST"), users);
        assert_eq!(crate::validate::validate(&p).len(), 0);
    }

    /// Renaming a sound and a song keeps every reference, and the result validates.
    #[test]
    fn rename_audio_everywhere() {
        let mut p = sample();
        // The engine sounds keep their ids, so rename a custom one.
        let mut chime = p.sounds[0].clone();
        "CHIME".clone_into(&mut chime.id);
        p.sounds.push(chime);
        "CHIME".clone_into(&mut p.consumables[0].sound);
        let sound = "CHIME".to_owned();
        let song = p.levels[0].music.clone();
        let inst = p.songs[0].lead.clone();
        let (su, mu) = (p.sound_users(&sound).len(), p.song_users(&song).len());
        assert_ne!(mu, 0);

        p.rename_sound(&sound, "THUMP");
        p.rename_song(&song, "TUNE");
        p.rename_instrument(&inst, "PIPE");
        assert_eq!(p.sound_users("THUMP").len(), su);
        assert_eq!(p.song_users("TUNE").len(), mu);
        assert_eq!(p.instrument_users(&inst).len(), 0);
        assert_eq!(crate::validate::validate(&p).len(), 0);
    }
}
