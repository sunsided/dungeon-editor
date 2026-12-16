//! A conversation simulator for the editor: it plays a talk script the way the game does,
//! on a small hero state that the user can change.
//!
//! A port of the original editor's simulator. It stops at each `SAY` and `ASK` and logs the
//! effects of the other actions.

use std::collections::{BTreeMap, BTreeSet};

use super::{Action, Cond};
use crate::model::Project;

/// The most nested lists the simulator follows. Deeper lists are skipped.
const MAX_NESTING: usize = 64;

/// The most log lines the simulator keeps; older lines go.
const MAX_LOG: usize = 200;

/// The hero state that a conversation reads and changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroState {
    /// The quest flags that are set.
    pub flags: BTreeSet<String>,
    /// The count of each consumable, by id.
    pub items: BTreeMap<String, u8>,
    /// The keys.
    pub keys: u8,
    /// The gold.
    pub gold: u16,
    /// The person left for good (`TAKE`).
    pub gone: bool,
}

impl HeroState {
    /// The state of a new game of `p`.
    #[must_use]
    pub fn new(p: &Project) -> Self {
        Self {
            flags: BTreeSet::new(),
            items: p
                .consumables
                .iter()
                .map(|c| (c.id.clone(), c.start))
                .collect(),
            keys: p.player.keys,
            gold: 0,
            gone: false,
        }
    }

    /// Whether `cond` holds.
    #[must_use]
    pub fn holds(&self, cond: &Cond) -> bool {
        let (base, negated) = cond.base();
        let v = match base {
            Cond::Flag(f) => self.flags.contains(f),
            Cond::Item { id, count } => self.items.get(id).copied().unwrap_or(0) >= *count,
            Cond::Keys(n) => self.keys >= *n,
            Cond::Gold(n) => self.gold >= *n,
            Cond::Not(_) => false,
        };
        v != negated
    }
}

/// What the conversation waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wait {
    /// Nothing: the conversation is over.
    Done,
    /// The player confirms a page of dialogue.
    Next,
    /// The player answers YES or NO.
    YesNo,
}

/// A conversation in progress.
#[derive(Debug, Clone)]
pub struct Talk {
    /// The hero state.
    pub state: HeroState,
    /// The text in the message box.
    pub text: String,
    /// What happened, oldest first.
    pub log: Vec<String>,
    /// The action lists to go on with, innermost last, each with the next index.
    frames: Vec<(Vec<Action>, usize)>,
    /// The YES and NO lists of the open question.
    question: Option<(Vec<Action>, Vec<Action>)>,
    /// What the conversation waits for.
    pub wait: Wait,
}

impl Talk {
    /// A simulator with the hero state of a new game of `p`.
    #[must_use]
    pub fn new(p: &Project) -> Self {
        Self {
            state: HeroState::new(p),
            text: String::new(),
            log: Vec::new(),
            frames: Vec::new(),
            question: None,
            wait: Wait::Done,
        }
    }

    /// Start talking to `name`, whose script is `talk`. The hero state carries over.
    pub fn start(&mut self, name: &str, talk: &[Action]) {
        if self.state.gone {
            self.note("they are gone (TAKE); reset to meet them again".into());
            return;
        }

        self.note(format!("you talk to {name}"));
        self.text.clear();
        self.frames = vec![(talk.to_vec(), 0)];
        self.question = None;
        self.run();
        if self.wait == Wait::Done && self.text.is_empty() {
            self.note("(nothing is said)".into());
        }
    }

    /// Confirm the page of dialogue.
    pub fn next(&mut self) {
        if self.wait == Wait::Next {
            self.run();
        }
    }

    /// Answer the open question.
    pub fn answer(&mut self, yes: bool) {
        let Some((y, n)) = self.question.take() else {
            return;
        };

        self.note(
            if yes {
                "you answer YES"
            } else {
                "you answer NO"
            }
            .into(),
        );
        self.push(if yes { y } else { n });
        self.run();
    }

    /// Run actions until the conversation waits or ends.
    fn run(&mut self) {
        self.wait = Wait::Done;
        while let Some(action) = self.next_action() {
            if let Some(w) = self.act(action) {
                self.wait = w;
                return;
            }
        }
    }

    /// The next action, leaving finished lists.
    fn next_action(&mut self) -> Option<Action> {
        loop {
            let (list, i) = self.frames.last_mut()?;
            if let Some(a) = list.get(*i) {
                *i += 1;
                return Some(a.clone());
            }

            self.frames.pop();
        }
    }

    /// Enter the nested list `list`, unless the nesting is too deep.
    fn push(&mut self, list: Vec<Action>) {
        if self.frames.len() < MAX_NESTING {
            self.frames.push((list, 0));
        }
    }

    /// Do one action. Returns what the conversation now waits for, if it waits.
    fn act(&mut self, action: Action) -> Option<Wait> {
        let st = &mut self.state;
        let line = match action {
            Action::Say(t) => {
                self.text = t;
                return Some(Wait::Next);
            }
            Action::Ask { question, yes, no } => {
                self.text = question;
                self.question = Some((yes, no));
                return Some(Wait::YesNo);
            }
            Action::If {
                cond,
                then,
                otherwise,
            } => {
                let branch = if st.holds(&cond) { then } else { otherwise };
                self.push(branch);
                return None;
            }
            Action::Msg(t) => {
                let line = format!("shows: {}", t.replace('|', " "));
                self.text = t;
                line
            }
            other => effect(st, other),
        };

        self.note(line);
        None
    }

    /// Add a line to the log.
    fn note(&mut self, line: String) {
        if self.log.len() >= MAX_LOG {
            self.log.remove(0);
        }

        self.log.push(line);
    }
}

/// Apply an action without a wait to `st`, and describe it.
fn effect(st: &mut HeroState, action: Action) -> String {
    match action {
        Action::Set(f) => {
            let line = format!("flag {f} set");
            st.flags.insert(f);
            line
        }
        Action::Clear(f) => {
            let line = format!("flag {f} cleared");
            st.flags.remove(&f);
            line
        }
        Action::Item { id, count } => {
            let n = st.items.entry(id.clone()).or_default();
            *n = n.saturating_add(count).min(99);
            format!("you get {count} {id}")
        }
        Action::TakeItem { id, count } => {
            let n = st.items.entry(id.clone()).or_default();
            *n = n.saturating_sub(count);
            format!("gives away {count} {id}")
        }
        Action::Keys(n) => {
            st.keys = st.keys.saturating_add(n).min(99);
            format!("you get {n} key(s)")
        }
        Action::Gold(n) => {
            st.gold = st.gold.saturating_add(n);
            format!("you get {n} gold")
        }
        Action::Pay(n) => {
            st.gold = st.gold.saturating_sub(n);
            format!("you pay {n} gold")
        }
        Action::Take => {
            st.gone = true;
            "they leave for good".into()
        }
        other => describe(&other),
    }
}

/// The log line of an action that does not change the hero state here.
fn describe(action: &Action) -> String {
    match action {
        Action::Heal => "HP and MP restored".into(),
        Action::Shop => "the shop opens".into(),
        Action::Tele { x, y, .. } => format!("you are teleported to {x},{y}"),
        Action::Stairs { level, x, y, .. } => format!("you go to {level} {x},{y}"),
        Action::Open { x, y } => format!("the wall at {x},{y} opens"),
        Action::Sound(s) => format!("sound {s}"),
        Action::Win => "the quest is won: the ending plays".into(),
        other => other.name().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A script with a question, a flag and a branch on the flag.
    fn script() -> Vec<Action> {
        vec![Action::If {
            cond: Cond::Not(Box::new(Cond::Flag("MET".into()))),
            then: vec![
                Action::Say("HELLO".into()),
                Action::Ask {
                    question: "GOLD?".into(),
                    yes: vec![Action::Gold(5), Action::Set("MET".into())],
                    no: vec![Action::Msg("PITY".into())],
                },
            ],
            otherwise: vec![Action::Say("AGAIN?".into())],
        }]
    }

    /// The simulator stops at SAY and ASK, follows the answer, and the state carries over.
    #[test]
    fn talk_follows_branches() {
        let p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        let mut t = Talk::new(&p);
        t.start("BOB", &script());
        assert_eq!((t.wait.clone(), t.text.as_str()), (Wait::Next, "HELLO"));
        t.next();
        assert_eq!((t.wait.clone(), t.text.as_str()), (Wait::YesNo, "GOLD?"));
        t.answer(true);
        assert_eq!(t.wait, Wait::Done);
        assert_eq!(t.state.gold, 5);
        assert!(t.state.flags.contains("MET"));

        t.start("BOB", &script());
        assert_eq!(t.text, "AGAIN?", "the flag changes the branch");
    }
}
