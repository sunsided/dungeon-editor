//! The script language of level events and people's talk.
//!
//! A script is a list of [`Action`]s. [`Action::If`] and [`Action::Ask`] hold nested lists,
//! so a script is a tree. Scripts run in order from the first action.

pub mod talk;

use serde::{Deserialize, Serialize};

use crate::model::Facing;

/// One step of an event or talk script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Action {
    /// Show a page of dialogue and wait for the player to confirm it.
    Say(String),
    /// Ask a YES or NO question, then run the list for the answer.
    Ask {
        /// The question text. A `|` starts a new line.
        question: String,
        /// The actions for YES.
        yes: Vec<Action>,
        /// The actions for NO.
        no: Vec<Action>,
    },
    /// Test a condition, then run one of two lists.
    If {
        /// The condition to test.
        cond: Cond,
        /// The actions when the condition holds.
        then: Vec<Action>,
        /// The actions when the condition does not hold.
        #[serde(rename = "else", default)]
        otherwise: Vec<Action>,
    },
    /// Set a quest flag.
    Set(String),
    /// Clear a quest flag.
    Clear(String),
    /// Show a message without a wait.
    Msg(String),
    /// Give items to the hero.
    Item {
        /// The consumable id.
        id: String,
        /// The number of items, 1 to 99.
        count: u8,
    },
    /// Take items from the hero.
    TakeItem {
        /// The consumable id.
        id: String,
        /// The number of items, 1 to 99.
        count: u8,
    },
    /// Give keys, 1 to 99.
    Keys(u8),
    /// Give gold, 1 to 65535.
    Gold(u16),
    /// Take gold, 1 to 65535.
    Pay(u16),
    /// Restore all HP and MP.
    Heal,
    /// Open the shop of this level.
    Shop,
    /// Move the hero to a cell on this level.
    Tele {
        /// Target column.
        x: u8,
        /// Target row.
        y: u8,
        /// The direction the hero faces after the move.
        face: Facing,
    },
    /// Move the hero to a cell on another level.
    Stairs {
        /// The id of the target level.
        level: String,
        /// Target column.
        x: u8,
        /// Target row.
        y: u8,
        /// The direction the hero faces after the move.
        face: Facing,
    },
    /// Remove the object on this cell for good.
    Take,
    /// Open a wall cell on this level.
    Open {
        /// Column of the wall.
        x: u8,
        /// Row of the wall.
        y: u8,
    },
    /// Play a sound effect by its id.
    Sound(String),
    /// Win the quest. The ending follows.
    Win,
}

/// A condition of [`Action::If`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Cond {
    /// The quest flag is set.
    Flag(String),
    /// The hero has at least `count` of the consumable `id`.
    Item {
        /// The consumable id.
        id: String,
        /// The minimum count, 0 to 255.
        count: u8,
    },
    /// The hero has at least this many keys.
    Keys(u8),
    /// The hero has at least this much gold.
    Gold(u16),
    /// The inner condition does not hold.
    Not(Box<Cond>),
}

impl Action {
    /// The upstream name of the action, such as `"SAY"`.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Say(_) => "SAY",
            Self::Ask { .. } => "ASK",
            Self::If { .. } => "IF",
            Self::Set(_) => "SET",
            Self::Clear(_) => "CLEAR",
            Self::Msg(_) => "MSG",
            Self::Item { .. } => "ITEM",
            Self::TakeItem { .. } => "TAKEITEM",
            Self::Keys(_) => "KEYS",
            Self::Gold(_) => "GOLD",
            Self::Pay(_) => "PAY",
            Self::Heal => "HEAL",
            Self::Shop => "SHOP",
            Self::Tele { .. } => "TELE",
            Self::Stairs { .. } => "STAIRS",
            Self::Take => "TAKE",
            Self::Open { .. } => "OPEN",
            Self::Sound(_) => "SOUND",
            Self::Win => "WIN",
        }
    }

    /// The nested action lists of this action: two for `IF` and `ASK`, none otherwise.
    #[must_use]
    pub fn branches(&self) -> [&[Action]; 2] {
        match self {
            Self::If {
                then, otherwise, ..
            } => [then, otherwise],
            Self::Ask { yes, no, .. } => [yes, no],
            _ => [&[], &[]],
        }
    }
}

impl Cond {
    /// The condition with all `NOT` wrappers removed, and whether their count is odd.
    #[must_use]
    pub fn base(&self) -> (&Cond, bool) {
        let mut cond = self;
        let mut negated = false;
        while let Self::Not(inner) = cond {
            cond = inner;
            negated = !negated;
        }

        (cond, negated)
    }
}

/// Visit every action of `actions` and of all nested lists, depth first.
///
/// The depth of the walk is the nesting depth of the script. The walk uses an explicit stack,
/// so deep scripts cannot overflow the call stack.
pub fn walk<'a>(actions: &'a [Action], mut visit: impl FnMut(&'a Action)) {
    let mut stack: Vec<&'a [Action]> = vec![actions];
    while let Some(list) = stack.pop() {
        for action in list {
            visit(action);
            for branch in action.branches().into_iter().rev() {
                if !branch.is_empty() {
                    stack.push(branch);
                }
            }
        }
    }
}

/// Visit every action of `actions` and of all nested lists, to change them.
///
/// Like [`walk`], the walk uses an explicit stack. A list is visited after the action that
/// holds it, so a visit can replace the nested lists before the walk reaches them.
pub fn walk_mut(actions: &mut [Action], mut visit: impl FnMut(&mut Action)) {
    let mut stack: Vec<&mut [Action]> = vec![actions];
    while let Some(list) = stack.pop() {
        for action in list {
            visit(action);
            match action {
                Action::If {
                    then, otherwise, ..
                } => {
                    stack.push(otherwise);
                    stack.push(then);
                }
                Action::Ask { yes, no, .. } => {
                    stack.push(no);
                    stack.push(yes);
                }
                _ => {}
            }
        }
    }
}

impl Cond {
    /// The condition with every `NOT` wrapper removed, to change it.
    pub fn base_mut(&mut self) -> &mut Cond {
        let mut cond = self;
        loop {
            match cond {
                Self::Not(inner) => cond = inner,
                other => return other,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk visits nested actions of both branches.
    #[test]
    fn walk_visits_nested_actions() {
        let script = vec![Action::If {
            cond: Cond::Not(Box::new(Cond::Flag("MET".into()))),
            then: vec![Action::Set("MET".into())],
            otherwise: vec![Action::Ask {
                question: "Q".into(),
                yes: vec![Action::Heal],
                no: vec![],
            }],
        }];
        let mut names = Vec::new();
        walk(&script, |a| names.push(a.name()));

        assert_eq!(names.len(), 4);
        assert!(names.contains(&"HEAL"));
        assert!(names.contains(&"SET"));
    }

    /// `base` removes a double negation and reports an even count.
    #[test]
    fn cond_base_counts_negations() {
        let c = Cond::Not(Box::new(Cond::Not(Box::new(Cond::Keys(1)))));

        assert_eq!(c.base(), (&Cond::Keys(1), false));
    }
}
