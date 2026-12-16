//! The Levels tab: level list and settings, the map painter, the cell inspector and the
//! live first-person preview.
//!
//! ```mermaid
//! graph LR
//!   side[level list and settings] --- map[map painter]
//!   map --- inspector[cell inspector]
//!   inspector --- preview[3D preview]
//! ```

mod generate;
mod inspector;
mod map;
mod preview;
mod side;

use dungeon_core::model::{Cell, Level, Project, Theme};
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::textures::Textures;

/// A map tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// Click to select a cell.
    #[default]
    Select,
    /// Click or drag to paint map characters.
    Paint,
    /// Click to place an object.
    Object,
    /// Click to place scenery.
    Scenery,
    /// Click to remove the object, scenery and event of a cell.
    Erase,
    /// Click to set the game start.
    Start,
}

impl Tool {
    /// All tools, in toolbar order.
    const ALL: [Tool; 6] = [
        Tool::Select,
        Tool::Paint,
        Tool::Object,
        Tool::Scenery,
        Tool::Erase,
        Tool::Start,
    ];

    /// The toolbar label.
    fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Paint => "Paint",
            Self::Object => "Object",
            Self::Scenery => "Scenery",
            Self::Erase => "Erase",
            Self::Start => "Start",
        }
    }
}

/// The interface state of the Levels tab.
pub struct LevelsUi {
    /// The active map tool.
    tool: Tool,
    /// The map character that the paint tool draws.
    brush: char,
    /// The kind that the object tool places.
    object_kind: String,
    /// The count that the object tool places: monster group size, or item count.
    object_count: u8,
    /// The kind that the scenery tool places.
    scenery_kind: String,
    /// Show unreachable cells and arrivals.
    show_reach: bool,
    /// Show the path from the nearest arrival to the selected cell.
    show_path: bool,
    /// The size of one map cell on screen, in points.
    cell_px: f32,
    /// The 3D preview.
    preview: preview::Preview,
    /// The generator dialog.
    generate: generate::Dialog,
    /// The level id being edited, applied when the field loses focus.
    id_edit: Option<String>,
    /// A test play from this place was asked for.
    pub test_from: Option<dungeon_core::model::Start>,
}

impl Default for LevelsUi {
    fn default() -> Self {
        Self {
            tool: Tool::Select,
            brush: '#',
            object_kind: String::new(),
            object_count: 1,
            scenery_kind: String::new(),
            show_reach: true,
            show_path: false,
            cell_px: 20.0,
            preview: preview::Preview::default(),
            generate: generate::Dialog::default(),
            id_edit: None,
            test_from: None,
        }
    }
}

/// Draw the Levels tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, lui: &mut LevelsUi) {
    if state.project.levels.is_empty() {
        side::empty(ui, state);
        return;
    }

    state.sel.level = state.sel.level.min(state.project.levels.len() - 1);

    egui::Panel::left("levels_side")
        .resizable(true)
        .default_size(260.0)
        .show(ui, |ui| side::show(ui, state, lui));
    egui::Panel::right("levels_right")
        .resizable(true)
        .default_size(420.0)
        .show(ui, |ui| {
            preview::show(ui, state, lui);
            ui.separator();
            inspector::show(ui, state, tex, lui);
        });
    egui::CentralPanel::default().show(ui, |ui| map::show(ui, state, tex, lui));

    generate::window(ui.ctx(), state, &mut lui.generate);
}

/// The selected level and its texture set, or `None` when the texture set is unknown.
fn level_and_theme(project: &Project, index: usize) -> Option<(&Level, &Theme)> {
    let level = project.levels.get(index)?;
    let theme = project.theme(&level.theme)?;
    Some((level, theme))
}

/// A level of `size` by `size` cells: wall border, open inside.
#[must_use]
pub fn blank_level(project: &Project, id: String, size: u8) -> Level {
    let theme = project.themes.first();
    let wall = theme.and_then(|t| t.walls.first()).map_or('#', |w| w.ch);
    let open = theme.map_or('.', |t| t.open_as);
    let n = usize::from(size);
    let map = (0..n)
        .map(|y| {
            (0..n)
                .map(|x| {
                    if x == 0 || y == 0 || x + 1 == n || y + 1 == n {
                        wall
                    } else {
                        open
                    }
                })
                .collect()
        })
        .collect();

    Level {
        id,
        name: "NEW LEVEL".into(),
        theme: theme.map(|t| t.id.clone()).unwrap_or_default(),
        music: project
            .songs
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_default(),
        palette: project
            .palettes
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default(),
        map,
        events: Vec::new(),
        objects: Vec::new(),
        decor: Vec::new(),
        shop: None,
    }
}

/// A short description of the map character `ch` in `theme`.
#[must_use]
fn describe(theme: &Theme, ch: char) -> String {
    use dungeon_core::model::CellKind;
    match theme.cell_kind(ch) {
        CellKind::Wall(i) => format!("wall {} ('{ch}')", i + 1),
        CellKind::Door => "door (D)".into(),
        CellKind::Locked => "locked door (L)".into(),
        CellKind::Stairs => "stairs (S)".into(),
        CellKind::Secret => "secret wall (X)".into(),
        CellKind::Extra => format!("extra wall ('{ch}')"),
        CellKind::Open(o) => format!(
            "{} / {} ('{ch}')",
            o.floor,
            o.ceil.as_deref().unwrap_or("sky")
        ),
        CellKind::Unknown => format!("unknown '{ch}'"),
    }
}

/// The cell under the selection, if it is on the map.
fn selected_cell(state: &State) -> Option<Cell> {
    let level = state.project.levels.get(state.sel.level)?;
    let cell = state.sel.cell?;
    level.cell(cell).map(|_| cell)
}
