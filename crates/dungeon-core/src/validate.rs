//! Project checks: every problem that stops a game from working, with its place.
//!
//! The checks follow the upstream content compiler, minus the Genesis-only encoding limits.
//! Each [`Diagnostic`] has a [`Loc`], so the editor can jump to the problem.

mod content;
mod levels;
mod look;
mod music;
mod screens;
mod text;

pub use text::wrap;

use crate::model::{Cell, Project};

/// An editor tab, as the place of a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    /// The game settings: title, texts, start, hero.
    Game,
    /// The levels.
    Levels,
    /// The texture sets.
    Themes,
    /// The monsters and sprite sizes.
    Monsters,
    /// The props.
    Props,
    /// The people.
    Npcs,
    /// The scenery.
    Decor,
    /// Weapons, armours, consumables and loot.
    Items,
    /// The sound effects.
    Sounds,
    /// Songs and instruments.
    Music,
    /// The palettes.
    Palettes,
    /// The font and HUD tiles.
    Font,
    /// The screen layouts.
    Screens,
}

/// The place of a problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loc {
    /// The tab that edits the broken part.
    pub tab: Tab,
    /// The id of the broken item on the tab, if any.
    pub id: Option<String>,
    /// The id of the level, for problems on a level.
    pub level: Option<String>,
    /// The cell on the level, if the problem has one.
    pub cell: Option<Cell>,
    /// The screen name, for layout problems.
    pub screen: Option<String>,
}

impl Loc {
    /// A place on `tab` only.
    #[must_use]
    pub fn tab(tab: Tab) -> Self {
        Self {
            tab,
            id: None,
            level: None,
            cell: None,
            screen: None,
        }
    }

    /// A place on the item `id` of `tab`.
    #[must_use]
    pub fn item(tab: Tab, id: &str) -> Self {
        Self {
            id: Some(id.to_owned()),
            ..Self::tab(tab)
        }
    }

    /// A place on the level `level`, at `cell` if given.
    #[must_use]
    pub fn level(level: &str, cell: Option<Cell>) -> Self {
        Self {
            level: Some(level.to_owned()),
            cell,
            ..Self::tab(Tab::Levels)
        }
    }

    /// A place on the screen layout `screen`.
    #[must_use]
    pub fn screen(screen: Option<&str>) -> Self {
        Self {
            screen: screen.map(str::to_owned),
            ..Self::tab(Tab::Screens)
        }
    }
}

/// One problem in a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// What is wrong, in one line.
    pub msg: String,
    /// Where it is.
    pub loc: Loc,
}

/// Check `project` and return all problems found, in a stable order.
#[must_use]
pub fn validate(project: &Project) -> Vec<Diagnostic> {
    let mut c = Checker::new(project);

    screens::check(&mut c);
    content::check(&mut c);
    levels::check(&mut c);
    look::check(&mut c);
    music::check(&mut c);

    c.out
}

/// The state of one validation run.
struct Checker<'a> {
    /// The project under test.
    p: &'a Project,
    /// The problems found so far.
    out: Vec<Diagnostic>,
    /// The width of the message box in characters, from the screen layouts.
    msg_w: usize,
}

impl<'a> Checker<'a> {
    /// A checker for `project` with no problems yet.
    fn new(project: &'a Project) -> Self {
        Self {
            p: project,
            out: Vec::new(),
            msg_w: 28,
        }
    }

    /// Record a problem.
    fn err(&mut self, loc: Loc, msg: impl Into<String>) {
        self.out.push(Diagnostic {
            msg: msg.into(),
            loc,
        });
    }

    /// Record a problem when `ok` is false. Returns `ok`.
    fn need(&mut self, ok: bool, loc: impl FnOnce() -> Loc, msg: impl FnOnce() -> String) -> bool {
        if !ok {
            self.err(loc(), msg());
        }

        ok
    }

    /// Check a message text: font characters only, and it fits in two message lines.
    fn text(&mut self, text: &str, what: &str, loc: impl Fn() -> Loc) {
        let bad = text::missing_chars(text);
        if !bad.is_empty() {
            self.err(
                loc(),
                format!("{what}: characters missing from the font: '{bad}' in \"{text}\""),
            );
            return;
        }

        let w = self.msg_w;
        self.need(text::fits(text, w, 2), loc, || {
            format!("{what}: does not fit in 2 message lines of {w}: \"{text}\"")
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;

    /// The upstream sample game.
    pub(super) fn sample() -> Project {
        crate::io::import_upstream_json(include_str!("../../../tests/fixtures/default.json"))
            .expect("the sample imports")
    }

    /// Whether some problem message contains `needle`.
    pub(super) fn has(diags: &[Diagnostic], needle: &str) -> bool {
        diags.iter().any(|d| d.msg.contains(needle))
    }

    /// The sample game has no problems.
    #[test]
    fn sample_is_clean() {
        let diags = validate(&sample());

        assert!(diags.is_empty(), "{diags:#?}");
    }
}
