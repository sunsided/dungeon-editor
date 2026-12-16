//! The dungeon editor: an egui editor for first-person dungeon crawlers, on game-toolkit.
//!
//! Run with an optional project file: `dungeon-editor [game.nova | upstream.json]`.
#![forbid(unsafe_code)]

mod app;
mod play;
mod problems;
mod state;
mod tabs;
mod textures;
mod widgets;

use game_toolkit::prelude::*;

fn main() -> Result<()> {
    env_logger::init();
    run::<app::EditorApp>(AppConfig {
        title: "Dungeon Editor".into(),
        width: 1440,
        height: 900,
        ..Default::default()
    })
}
