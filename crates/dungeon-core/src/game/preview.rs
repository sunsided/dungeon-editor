//! A still picture of one screen layout, for the editor: the game draws the screen with
//! its own HUD code and sample values, and nothing runs.

use std::cell::RefCell;
use std::rc::Rc;

use crate::model::Project;
use crate::screens::Layout;

use super::io::{Io, Shared};
use super::{Engine, Options, StartError, View};

/// The sample message of the explore and ending screens.
const SAMPLE_MESSAGE: &str = "A MESSAGE APPEARS HERE AND WRAPS TO A SECOND LINE";

/// The sample battle menu.
const SAMPLE_MENU: [&str; 4] = ["FIGHT", "MAGIC", "ITEM", "RUN"];

/// Draw screen `name` of `p` as the game shows it at the start cell, with sample values in
/// the message box, the menu and the battle enemy name.
///
/// # Errors
///
/// Returns [`StartError`] when the game has no levels or the screen layouts do not parse.
pub fn preview(p: &Project, name: &str) -> Result<View, StartError> {
    if p.levels.is_empty() {
        return Err(StartError::NoLevels);
    }

    let layout = Layout::parse(&p.screens).map_err(StartError::Layout)?;
    let io = Io::new(Rc::new(RefCell::new(Shared::default())));
    let mut engine = Engine::new(p, layout, io, Options::default());
    engine.enter_level();
    engine.draw_static_hud();
    engine.draw_sample(name);

    Ok(engine.still_view())
}

impl Engine<'_> {
    /// Draw screen `name` and fill its fields with the run's values or sample values.
    fn draw_sample(&mut self, name: &str) {
        match name {
            "battle" => {
                self.draw_screen("battle");
                self.draw_status();
                let enemy = self.p.monsters.first().map(|m| format!("{} X3", m.name));
                self.field_text('e', &enemy.unwrap_or_default());
                self.draw_menu(&SAMPLE_MENU, 0);
            }
            "status" => self.draw_status_screen(),
            "ending" => {
                self.draw_ending_screen();
                self.message(SAMPLE_MESSAGE);
            }
            "title" => self.draw_screen("title"),
            _ => self.message(SAMPLE_MESSAGE),
        }
    }

    /// The view as it is now, without a wait.
    fn still_view(&self) -> View {
        View {
            hud: self.hud.clone(),
            motion: self.motion,
            palette: self.palette.clone(),
            lineup: None,
            automap: false,
            overlay: None,
            run: Some(self.run.clone()),
            prompt: self.prompt.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Tile;
    use crate::io::import_upstream_json;
    use crate::screens::SCREEN_NAMES;

    /// The upstream sample game.
    const SAMPLE: &str = include_str!("../../../../tests/fixtures/default.json");

    /// Every screen of the sample draws text, and the battle screen shows the menu cursor.
    #[test]
    fn sample_screens_draw() {
        let p = import_upstream_json(SAMPLE).expect("the sample imports");
        for name in SCREEN_NAMES {
            let v = preview(&p, name).expect("the sample screens parse");
            let glyphs = (0..28)
                .flat_map(|y| (0..32).map(move |x| (x, y)))
                .filter(|&(x, y)| matches!(v.hud.get(x, y), Tile::Glyph(_)))
                .count();
            assert!(glyphs > 10, "screen {name} has {glyphs} glyphs");
        }

        let battle = preview(&p, "battle").expect("the sample screens parse");
        let cursor = (0..28).any(|y| (0..32).any(|x| battle.hud.get(x, y) == Tile::Glyph('>')));
        assert!(cursor, "the battle menu shows its cursor");
    }
}
