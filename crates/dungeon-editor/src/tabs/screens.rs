//! The Screens tab: each screen as a 32 by 28 text grid, its problems, and a preview that
//! the game draws with sample values.

use dungeon_core::game::preview;
use dungeon_core::render::screen::{SCREEN_PX_H, SCREEN_PX_W, compose};
use dungeon_core::screens::{
    FIELDS, Layout, SCREEN_H, SCREEN_NAMES, replace_section, section_rows,
};
use game_toolkit::prelude::egui;

use crate::state::{State, sample};
use crate::textures::upload;

/// The scale of the preview.
const SCALE: f32 = 2.0;

/// The layout characters that are not fields, with what they draw.
const KEYS: [(&str, &str); 4] = [
    (
        "v",
        "the 3D view: the top 24 rows, full width, on every screen",
    ),
    ("m", "the minimap (up to 16 by 16)"),
    ("# @", "frames: each group outlines a rectangle"),
    ("A-Z 0-9 !'+,-./:>?", "text, drawn as it is"),
];

/// The interface state of the Screens tab.
pub struct ScreensUi {
    /// The screen being edited.
    name: &'static str,
    /// The text of the screen while the text field has the focus.
    buf: Option<String>,
    /// The preview pixels, reused between frames.
    rgba: Vec<u8>,
    /// The preview texture.
    texture: Option<egui::TextureHandle>,
}

impl Default for ScreensUi {
    fn default() -> Self {
        Self {
            name: "explore",
            buf: None,
            rgba: Vec::new(),
            texture: None,
        }
    }
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, sui: &mut ScreensUi) {
    ui.horizontal(|ui| {
        for name in SCREEN_NAMES {
            if ui.selectable_label(sui.name == name, name).clicked() {
                sui.name = name;
                sui.buf = None;
            }
        }

        ui.separator();
        if ui.button("Reset this screen").clicked() {
            let rows = section_rows(&sample().screens, sui.name).join("\n");
            state.project.screens = replace_section(&state.project.screens, sui.name, &rows);
            sui.buf = None;
            state.commit();
        }
    });
    ui.separator();

    egui::ScrollArea::both().show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                editor(ui, state, sui);
                problems(ui, state, sui.name);
            });
            ui.vertical(|ui| {
                ui.set_max_width(SCALE * f32::from(u16::try_from(SCREEN_PX_W).unwrap_or(256)));
                draw_preview(ui, state, sui);
                key(ui);
            });
        });
    });
}

/// The text grid of the screen. A change applies at once. The text that the field keeps
/// while it has the focus is dropped when the project changes under it, as by undo.
fn editor(ui: &mut egui::Ui, state: &mut State, sui: &mut ScreensUi) {
    let screens = &state.project.screens;
    let mut buf = sui
        .buf
        .take()
        .filter(|b| replace_section(screens, sui.name, b) == *screens)
        .unwrap_or_else(|| section_rows(screens, sui.name).join("\n"));
    let r = ui.add(
        egui::TextEdit::multiline(&mut buf)
            .font(egui::TextStyle::Monospace)
            .desired_width(egui::TextStyle::Monospace.resolve(ui.style()).size * 0.62 * 34.0)
            .desired_rows(SCREEN_H + 1)
            .id_salt(("screen_text", sui.name)),
    );
    if r.changed() {
        state.project.screens = replace_section(&state.project.screens, sui.name, &buf);
        state.touch();
    }

    if r.has_focus() {
        sui.buf = Some(buf);
    }
}

/// The problems of the layouts that concern this screen or all screens.
fn problems(ui: &mut egui::Ui, state: &State, name: &str) {
    let Err(errors) = Layout::parse(&state.project.screens) else {
        ui.weak("The layout is good.");
        return;
    };

    let bad = ui.visuals().error_fg_color;
    for e in errors.iter().filter(|e| e.screen.is_none_or(|s| s == name)) {
        let row = e
            .row
            .map(|r| format!("row {}: ", r + 1))
            .unwrap_or_default();
        ui.colored_label(bad, format!("{row}{}", e.msg));
    }

    let other = errors
        .iter()
        .filter(|e| e.screen.is_some_and(|s| s != name))
        .count();
    if other > 0 {
        ui.weak(format!("{other} more problem(s) on other screens."));
    }
}

/// The screen as the game draws it at the start cell, with sample values.
fn draw_preview(ui: &mut egui::Ui, state: &State, sui: &mut ScreensUi) {
    let view = match preview(&state.project, sui.name) {
        Ok(v) => v,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("No preview: {e}."));
            return;
        }
    };

    compose(&state.project, &view, 0, &mut sui.rgba);
    let size = [SCREEN_PX_W, SCREEN_PX_H];
    let t = upload(
        &mut sui.texture,
        ui.ctx(),
        "screen-preview",
        size,
        &sui.rgba,
    );
    ui.add(egui::Image::new(&t).fit_to_exact_size(t.resolution_vec2() * SCALE));
}

/// What the layout characters and the field letters mean.
fn key(ui: &mut egui::Ui) {
    ui.weak("Blank cells over the view are see-through. The other screens are drawn over the explore screen: rows equal to its rows stay as they are.");
    egui::Grid::new("screen_key").striped(true).show(ui, |ui| {
        for (k, what) in KEYS {
            ui.monospace(k);
            ui.label(what);
            ui.end_row();
        }

        for f in &FIELDS {
            ui.monospace(f.ch.to_string());
            let on = if f.screens == "*" {
                "all screens"
            } else {
                f.screens
            };
            ui.label(format!("{} ({on})", f.shows));
            ui.end_row();
        }
    });
}
