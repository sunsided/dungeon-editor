//! The problem bar: every validation problem, click to jump to it.

use game_toolkit::prelude::egui;

use crate::state::{State, tab_name};

/// Draw the problem list.
pub fn panel(ui: &mut egui::Ui, state: &mut State) {
    let n = state.problems.len();
    ui.horizontal(|ui| {
        if n == 0 {
            ui.colored_label(
                egui::Color32::LIGHT_GREEN,
                "No problems: the game is ready to play.",
            );
        } else {
            ui.colored_label(
                egui::Color32::from_rgb(255, 170, 90),
                format!("{n} problem(s). Click one to go there."),
            );
        }
    });

    let mut jump = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for d in &state.problems {
                let place = tab_name(d.loc.tab);
                if ui.link(format!("[{place}] {}", d.msg)).clicked() {
                    jump = Some(d.loc.clone());
                }
            }
        });

    if let Some(loc) = jump {
        state.jump_to(&loc);
    }
}
