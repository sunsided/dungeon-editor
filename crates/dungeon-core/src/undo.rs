//! Snapshot undo and redo.
//!
//! Each commit stores a full copy of the project before the change. A project is a few
//! hundred kilobytes, and the history is bounded, so this stays small and simple.

use crate::model::Project;

/// The default number of undo steps.
pub const DEFAULT_DEPTH: usize = 200;

/// Undo and redo stacks of project snapshots.
#[derive(Debug, Clone)]
pub struct History {
    /// Snapshots before each change, oldest first. At most `depth` entries.
    undo: Vec<Project>,
    /// Snapshots that redo restores, most recent last.
    redo: Vec<Project>,
    /// The maximum number of undo snapshots.
    depth: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new(DEFAULT_DEPTH)
    }
}

impl History {
    /// An empty history that keeps at most `depth` undo steps.
    #[must_use]
    pub fn new(depth: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            depth: depth.max(1),
        }
    }

    /// Record `before`, the project before a change. Clears the redo stack.
    pub fn commit(&mut self, before: Project) {
        if self.undo.len() >= self.depth {
            self.undo.remove(0);
        }

        self.undo.push(before);
        self.redo.clear();
    }

    /// Undo the last change of `current`. Returns `false` when there is nothing to undo.
    pub fn undo(&mut self, current: &mut Project) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };

        self.redo.push(std::mem::replace(current, before));
        true
    }

    /// Redo the last undone change of `current`. Returns `false` when there is nothing to
    /// redo.
    pub fn redo(&mut self, current: &mut Project) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };

        self.undo.push(std::mem::replace(current, after));
        true
    }

    /// Whether [`History::undo`] can undo a change.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether [`History::redo`] can redo a change.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Forget all history, for example after a new project is opened.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upstream sample game.
    fn sample() -> Project {
        crate::io::import_upstream_json(include_str!("../../../tests/fixtures/default.json"))
            .expect("the sample imports")
    }

    /// Undo restores the old project, and redo restores the change.
    #[test]
    fn undo_and_redo() {
        let mut p = sample();
        let mut h = History::new(2);
        let original = p.clone();

        h.commit(p.clone());
        p.levels[0].name = "CHANGED".into();
        let changed = p.clone();

        assert!(h.undo(&mut p));
        assert_eq!(p, original);
        assert!(h.redo(&mut p));
        assert_eq!(p, changed);
        assert!(!h.redo(&mut p));
    }

    /// The history drops its oldest step at the depth limit.
    #[test]
    fn depth_is_bounded() {
        let mut p = sample();
        let mut h = History::new(2);
        for _ in 0..3 {
            h.commit(p.clone());
        }

        assert!(h.undo(&mut p));
        assert!(h.undo(&mut p));
        assert!(!h.undo(&mut p));
    }
}
