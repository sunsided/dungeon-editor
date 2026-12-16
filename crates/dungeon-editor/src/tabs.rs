//! The editor tabs.

mod game;
mod items;
mod kinds;
mod levels;
mod monsters;
mod music;
mod npcs;
mod objects;
mod palettes;
mod sounds;
mod themes;

use dungeon_core::validate::Tab;
use game_toolkit::prelude::{Audio, egui};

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
    /// The Game tab.
    game: game::GameUi,
    /// The Monsters tab.
    monsters: monsters::MonstersUi,
    /// The People tab.
    npcs: npcs::NpcsUi,
    /// The Props and Scenery tabs.
    objects: objects::ObjectsUi,
    /// The Items tab.
    items: items::ItemsUi,
    /// The Sounds tab.
    sounds: sounds::SoundsUi,
    /// The Music tab.
    music: music::MusicUi,
    /// The test play window.
    pub play: PlayWindow,
}

/// Whether the editor has the tab yet.
#[must_use]
pub fn is_available(tab: Tab) -> bool {
    matches!(
        tab,
        Tab::Game
            | Tab::Levels
            | Tab::Themes
            | Tab::Monsters
            | Tab::Props
            | Tab::Npcs
            | Tab::Decor
            | Tab::Items
            | Tab::Sounds
            | Tab::Music
            | Tab::Palettes
    )
}

/// Draw the active tab.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    tex: &mut Textures,
    tabs: &mut TabsUi,
    audio: Option<&mut Audio>,
) {
    match state.tab {
        Tab::Levels => {
            levels::show(ui, state, tex, &mut tabs.levels);
            if let Some(start) = tabs.levels.test_from.take() {
                tabs.play.start(&state.project, Some(start));
            }
        }
        Tab::Themes => themes::show(ui, state, tex, &mut tabs.themes),
        Tab::Palettes => palettes::show(ui, state, tex, &mut tabs.palettes),
        Tab::Game => {
            game::show(ui, state, &mut tabs.game);
            if std::mem::take(&mut tabs.game.play_title) {
                tabs.play.start(&state.project, None);
            }
        }
        Tab::Monsters => monsters::show(ui, state, tex, &mut tabs.monsters),
        Tab::Npcs => npcs::show(ui, state, tex, &mut tabs.npcs),
        Tab::Props => objects::show_props(ui, state, tex, &mut tabs.objects),
        Tab::Decor => objects::show_decor(ui, state, tex, &mut tabs.objects),
        Tab::Items => items::show(ui, state, &mut tabs.items),
        Tab::Sounds => sounds::show(ui, state, &mut tabs.sounds, audio),
        Tab::Music => music::show(ui, state, &mut tabs.music, audio),
        _ => {
            ui.label("This tab is not available yet.");
        }
    }
}
