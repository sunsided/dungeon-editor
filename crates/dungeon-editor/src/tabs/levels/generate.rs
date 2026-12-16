//! The "Generate map" dialog: a new map for the selected level from `amaze`.

use dungeon_core::generate::{Params, Style, generate};
use game_toolkit::prelude::egui;

use super::level_and_theme;
use crate::state::State;

/// The state of the dialog.
pub struct Dialog {
    /// The dialog is open.
    pub open: bool,
    /// The settings of the next generation.
    params: Params,
    /// Also move the game start to the first floor cell, when the start is on this level.
    move_start: bool,
    /// The last error, shown under the buttons.
    error: Option<String>,
}

impl Default for Dialog {
    fn default() -> Self {
        Self {
            open: false,
            params: Params {
                style: Style::Rooms,
                seed: 1,
                fill_percent: 40,
                loops_percent: 30,
            },
            move_start: true,
            error: None,
        }
    }
}

/// Draw the dialog, if it is open.
pub fn window(ctx: &egui::Context, state: &mut State, dialog: &mut Dialog) {
    let mut open = dialog.open;
    egui::Window::new("Generate map")
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| body(ui, state, dialog));
    dialog.open = open && dialog.open;
}

/// The settings and the buttons.
fn body(ui: &mut egui::Ui, state: &mut State, dialog: &mut Dialog) {
    ui.label("Replaces the map of the selected level. Objects, scenery and events stay; check them after.");
    egui::Grid::new("gen").num_columns(2).show(ui, |ui| {
        ui.label("Style");
        egui::ComboBox::from_id_salt("gen_style")
            .selected_text(dialog.params.style.name())
            .show_ui(ui, |ui| {
                for s in Style::ALL {
                    ui.selectable_value(&mut dialog.params.style, s, s.name());
                }
            });
        ui.end_row();
        ui.label("Seed");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut dialog.params.seed));
            if ui.button("Random").on_hover_text("Random seed").clicked() {
                dialog.params.seed = random_seed();
            }
        });
        ui.end_row();
        if dialog.params.style.uses_fill() {
            ui.label("Floor %");
            ui.add(egui::Slider::new(&mut dialog.params.fill_percent, 5..=90));
            ui.end_row();
        } else if dialog.params.style == Style::Maze {
            ui.label("Loops %");
            ui.add(egui::Slider::new(&mut dialog.params.loops_percent, 0..=100))
                .on_hover_text("The chance that a dead end opens into a loop");
            ui.end_row();
        }
    });
    ui.checkbox(
        &mut dialog.move_start,
        "Move the game start here when it is on this level",
    );

    ui.horizontal(|ui| {
        if ui.button("Generate").clicked() {
            dialog.error = apply(state, dialog).err();
        }

        if ui.button("Close").clicked() {
            dialog.open = false;
        }
    });

    if let Some(e) = &dialog.error {
        ui.colored_label(egui::Color32::RED, e);
    }
}

/// Generate the map and put it on the selected level, as one undo step.
fn apply(state: &mut State, dialog: &Dialog) -> Result<(), String> {
    let li = state.sel.level;
    let p = &state.project;
    let (_, theme) = level_and_theme(p, li).ok_or("the level's texture set is unknown")?;
    let generated = generate(theme, p.limits.map_size, dialog.params).map_err(|e| e.to_string())?;

    let p = &mut state.project;
    let level = p.levels.get_mut(li).ok_or("no level is selected")?;
    level.map = generated.map;
    if dialog.move_start && p.start.level == level.id {
        p.start.x = generated.first_floor.x;
        p.start.y = generated.first_floor.y;
    }

    state.sel.cell = Some(generated.first_floor);
    state.commit();
    Ok(())
}

/// A seed from the clock: different on every click, and no extra dependency.
fn random_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    u64::from(nanos) % 1_000_000
}
