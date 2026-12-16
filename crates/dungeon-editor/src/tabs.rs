//! The editor tabs.

mod levels;

use dungeon_core::validate::Tab;
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::textures::Textures;

/// The interface state of all tabs, kept between frames.
#[derive(Default)]
pub struct TabsUi {
    /// The Levels tab.
    levels: levels::LevelsUi,
}

/// Whether the editor has the tab yet.
#[must_use]
pub fn is_available(tab: Tab) -> bool {
    matches!(tab, Tab::Levels)
}

/// Draw the active tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, tabs: &mut TabsUi) {
    match state.tab {
        Tab::Levels => levels::show(ui, state, tex, &mut tabs.levels),
        _ => {
            ui.label("This tab is not available yet.");
        }
    }
}
