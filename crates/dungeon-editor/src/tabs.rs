//! The editor tabs.

mod levels;
mod palettes;
mod themes;

use dungeon_core::validate::Tab;
use game_toolkit::prelude::egui;

use crate::play::PlayWindow;
use crate::state::State;
use crate::textures::Textures;

/// The interface state of all tabs, kept between frames.
#[derive(Default)]
pub struct TabsUi {
    /// The Levels tab.
    levels: levels::LevelsUi,
    /// The Texture sets tab.
    themes: themes::ThemesUi,
    /// The Palettes tab.
    palettes: palettes::PalettesUi,
    /// The test play window.
    pub play: PlayWindow,
}

/// Whether the editor has the tab yet.
#[must_use]
pub fn is_available(tab: Tab) -> bool {
    matches!(tab, Tab::Levels | Tab::Themes | Tab::Palettes)
}

/// Draw the active tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, tabs: &mut TabsUi) {
    match state.tab {
        Tab::Levels => {
            levels::show(ui, state, tex, &mut tabs.levels);
            if let Some(start) = tabs.levels.test_from.take() {
                tabs.play.start(&state.project, Some(start));
            }
        }
        Tab::Themes => themes::show(ui, state, tex, &mut tabs.themes),
        Tab::Palettes => palettes::show(ui, state, tex, &mut tabs.palettes),
        _ => {
            ui.label("This tab is not available yet.");
        }
    }
}
