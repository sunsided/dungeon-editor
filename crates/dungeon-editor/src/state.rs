//! The editor state: the open project, its file, undo history and problems.
//!
//! Widgets change [`State::project`] in place. At the end of each frame, [`State::settle`]
//! compares the project with the last committed copy. A change becomes one undo step when
//! the pointer is up and no edit came for a short time, so a drag or a typed word is one
//! step, not one per frame.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use dungeon_core::io;
use dungeon_core::model::{Cell, Project};
use dungeon_core::undo::History;
use dungeon_core::validate::{Diagnostic, Loc, Tab, validate};

/// The quiet time after the last change before it becomes an undo step.
const SETTLE: Duration = Duration::from_millis(400);

/// The sample game that a new project starts from (MIT, from the upstream editor).
const SAMPLE: &str = include_str!("../../../tests/fixtures/default.json");

/// The built-in sample game, the source of the defaults of the font, the HUD and the
/// screens.
///
/// # Panics
///
/// Never in a correct build: the sample is part of the binary and has a test.
#[must_use]
pub fn sample() -> Project {
    io::import_upstream_json(SAMPLE).expect("the built-in sample imports: tested in dungeon-core")
}

/// The editor tabs, in tab bar order.
pub const TABS: [Tab; 13] = [
    Tab::Game,
    Tab::Levels,
    Tab::Themes,
    Tab::Monsters,
    Tab::Npcs,
    Tab::Props,
    Tab::Decor,
    Tab::Items,
    Tab::Sounds,
    Tab::Music,
    Tab::Palettes,
    Tab::Font,
    Tab::Screens,
];

/// The display name of a tab.
#[must_use]
pub fn tab_name(tab: Tab) -> &'static str {
    match tab {
        Tab::Game => "Game",
        Tab::Levels => "Levels",
        Tab::Themes => "Texture sets",
        Tab::Monsters => "Monsters",
        Tab::Props => "Props",
        Tab::Npcs => "People",
        Tab::Decor => "Scenery",
        Tab::Items => "Items",
        Tab::Sounds => "Sounds",
        Tab::Music => "Music",
        Tab::Palettes => "Palettes",
        Tab::Font => "Font & HUD",
        Tab::Screens => "Screens",
    }
}

/// The selection that the tabs share.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    /// The index of the selected level.
    pub level: usize,
    /// The selected cell on the level.
    pub cell: Option<Cell>,
    /// The selected item id on the current tab, if the tab has a list.
    pub id: Option<String>,
    /// The selected screen on the Screens tab.
    pub screen: Option<String>,
}

/// The editor state.
pub struct State {
    /// The project. Widgets edit it in place.
    pub project: Project,
    /// The project as of the last undo step.
    committed: Project,
    /// The file the project was read from or last saved to, if any.
    pub path: Option<PathBuf>,
    /// The undo and redo history.
    history: History,
    /// The time of the last change that is not committed yet.
    pending_since: Option<Instant>,
    /// The problems of the committed project.
    pub problems: Vec<Diagnostic>,
    /// The project has changes since the last save.
    pub dirty: bool,
    /// The active tab.
    pub tab: Tab,
    /// The shared selection.
    pub sel: Selection,
    /// A change counter: it grows with every commit, undo and redo. Caches compare it.
    pub generation: u64,
    /// The last status message, such as a save confirmation or an error.
    pub status: Option<String>,
}

impl State {
    /// A state with the sample game, not tied to a file.
    ///
    /// # Panics
    ///
    /// Never in a correct build: the sample is part of the binary and has a test.
    #[must_use]
    pub fn new() -> Self {
        Self::with_project(sample(), None)
    }

    /// A state for `project`, read from `path` if given.
    #[must_use]
    pub fn with_project(project: Project, path: Option<PathBuf>) -> Self {
        let problems = validate(&project);
        Self {
            committed: project.clone(),
            project,
            path,
            history: History::default(),
            pending_since: None,
            problems,
            dirty: false,
            tab: Tab::Levels,
            sel: Selection::default(),
            generation: 0,
            status: None,
        }
    }

    /// Commit settled changes as one undo step. Call once at the end of every frame.
    ///
    /// `pointer_down` holds the commit back while a drag is in progress.
    pub fn settle(&mut self, pointer_down: bool) {
        if self.project != self.committed {
            let since = *self.pending_since.get_or_insert_with(Instant::now);
            if !pointer_down && since.elapsed() >= SETTLE {
                self.commit();
            }
        }
    }

    /// Mark the time of a change, so [`State::settle`] waits for a quiet moment.
    pub fn touch(&mut self) {
        self.pending_since = Some(Instant::now());
    }

    /// Commit any change now, as one undo step.
    pub fn commit(&mut self) {
        if self.project == self.committed {
            self.pending_since = None;
            return;
        }

        let before = std::mem::replace(&mut self.committed, self.project.clone());
        self.history.commit(before);
        self.after_change();
    }

    /// Undo the last change.
    pub fn undo(&mut self) {
        self.commit();
        if self.history.undo(&mut self.project) {
            self.committed = self.project.clone();
            self.after_change();
        }
    }

    /// Redo the last undone change.
    pub fn redo(&mut self) {
        self.commit();
        if self.history.redo(&mut self.project) {
            self.committed = self.project.clone();
            self.after_change();
        }
    }

    /// Whether [`State::undo`] has a step to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || self.project != self.committed
    }

    /// Whether [`State::redo`] has a step to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Update the problems, the dirty flag and the generation after a change.
    fn after_change(&mut self) {
        self.pending_since = None;
        self.problems = validate(&self.project);
        self.dirty = true;
        self.generation = self.generation.wrapping_add(1);
        self.clamp_selection();
    }

    /// Keep the selection inside the project after levels are removed.
    fn clamp_selection(&mut self) {
        let n = self.project.levels.len();
        if self.sel.level >= n {
            self.sel.level = n.saturating_sub(1);
        }
    }

    /// Replace the project, for example after a file is opened. Clears the history.
    pub fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        *self = Self::with_project(project, path);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Open a project file chosen by the user.
    pub fn open_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Projects", &["nova", "json"])
            .add_filter("NOVA project", &["nova"])
            .add_filter("Upstream JSON project", &["json"])
            .pick_file()
        else {
            return;
        };

        match io::load_path(&path) {
            Ok(project) => {
                let is_nova = path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("nova"));
                self.replace(project, is_nova.then(|| path.clone()));
                self.status = Some(format!("Opened {}", path.display()));
            }
            Err(e) => self.status = Some(format!("Cannot open {}: {e}", path.display())),
        }
    }

    /// Save to the current file, or ask for one.
    pub fn save(&mut self) {
        match self.path.clone() {
            Some(path) => self.save_to(&path),
            None => self.save_as_dialog(),
        }
    }

    /// Save to a file chosen by the user.
    pub fn save_as_dialog(&mut self) {
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("NOVA project", &["nova"])
            .set_file_name("game.nova")
            .save_file()
        else {
            return;
        };

        if path.extension().is_none() {
            path.set_extension("nova");
        }

        self.save_to(&path);
    }

    /// Save to `path`.
    fn save_to(&mut self, path: &std::path::Path) {
        self.commit();
        match io::save_path(&self.project, path) {
            Ok(()) => {
                self.path = Some(path.to_owned());
                self.dirty = false;
                self.status = Some(format!("Saved {}", path.display()));
            }
            Err(e) => self.status = Some(format!("Cannot save {}: {e}", path.display())),
        }
    }

    /// Go to the place of a problem.
    pub fn jump_to(&mut self, loc: &Loc) {
        self.tab = loc.tab;
        if let Some(i) = loc
            .level
            .as_deref()
            .and_then(|l| self.project.level_index(l))
        {
            self.sel.level = i;
        }

        self.sel.cell = loc.cell.or(self.sel.cell);
        self.sel.id.clone_from(&loc.id);
        self.sel.screen.clone_from(&loc.screen);
    }

    /// The title of the window: file name and a change marker.
    #[must_use]
    pub fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map_or_else(
            || "untitled".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let mark = if self.dirty { " *" } else { "" };
        format!("{name}{mark} - Dungeon Editor")
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settled edits become undo steps that undo and redo restore.
    #[test]
    fn settle_commits_and_undo_restores() {
        let mut s = State::new();
        let before = s.project.clone();
        s.project.levels[0].name = "X".into();
        s.commit();
        assert!(s.dirty);

        s.undo();
        assert_eq!(s.project, before);
        s.redo();
        assert_eq!(s.project.levels[0].name, "X");
    }

    /// A pending drag does not commit.
    #[test]
    fn drag_holds_commit() {
        let mut s = State::new();
        s.project.levels[0].name = "Y".into();
        s.pending_since = Some(
            Instant::now()
                .checked_sub(SETTLE * 2)
                .expect("the clock is past the epoch"),
        );
        s.settle(true);
        assert!(!s.dirty);

        s.settle(false);
        assert!(s.dirty);
    }
}
