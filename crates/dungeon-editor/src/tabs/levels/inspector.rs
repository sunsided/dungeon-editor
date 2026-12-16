//! The cell inspector: what is on the selected cell, and its event script.

use dungeon_core::model::{Cell, Event};
use game_toolkit::prelude::egui;

use super::{LevelsUi, describe, level_and_theme, selected_cell};
use crate::state::State;
use crate::textures::Textures;
use crate::widgets::drag_u8;
use crate::widgets::script::{self, Lists};

/// Draw the inspector of the selected cell.
pub fn show(ui: &mut egui::Ui, state: &mut State, _tex: &mut Textures, _lui: &mut LevelsUi) {
    let Some(cell) = selected_cell(state) else {
        ui.label("Select a cell on the map: the Select tool, or a right click with any tool.");
        return;
    };

    let li = state.sel.level;
    let Some((level, theme)) = level_and_theme(&state.project, li) else {
        return;
    };
    let ch = level.cell(cell).unwrap_or(' ');
    ui.strong(format!(
        "Cell {},{}: {}",
        cell.x,
        cell.y,
        describe(theme, ch)
    ));

    let lists = Lists::of(&state.project, cell);
    egui::ScrollArea::vertical()
        .id_salt("inspector")
        .show(ui, |ui| {
            contents(ui, state, cell);
            ui.separator();
            event(ui, state, &lists, cell);
        });
}

/// The object and the scenery on the cell, with their counts and remove buttons.
fn contents(ui: &mut egui::Ui, state: &mut State, cell: Cell) {
    let Some(level) = state.project.levels.get_mut(state.sel.level) else {
        return;
    };

    let mut remove_object = false;
    if let Some(o) = level.objects.iter_mut().find(|o| o.cell() == cell) {
        ui.horizontal(|ui| {
            ui.label(format!("Object: {}", o.kind));
            ui.label("count");
            drag_u8(ui, &mut o.count, 0..=255);
            remove_object = ui
                .small_button("x")
                .on_hover_text("Remove the object")
                .clicked();
        });
    }

    let mut remove_decor = false;
    if let Some(d) = level.decor.iter().find(|d| d.cell() == cell) {
        ui.horizontal(|ui| {
            ui.label(format!("Scenery: {}", d.kind));
            remove_decor = ui
                .small_button("x")
                .on_hover_text("Remove the scenery")
                .clicked();
        });
    }

    if remove_object {
        level.objects.retain(|o| o.cell() != cell);
    }

    if remove_decor {
        level.decor.retain(|d| d.cell() != cell);
    }

    if remove_object || remove_decor {
        state.commit();
    }
}

/// The event of the cell: add, remove, "once" and the script.
fn event(ui: &mut egui::Ui, state: &mut State, lists: &Lists, cell: Cell) {
    let Some(level) = state.project.levels.get_mut(state.sel.level) else {
        return;
    };
    let Some(index) = level.events.iter().position(|e| e.at == cell) else {
        if ui.button("Add an event to this cell").clicked() {
            level.events.push(Event {
                at: cell,
                once: true,
                actions: Vec::new(),
            });
            state.commit();
        }

        return;
    };

    let mut remove = false;
    let Some(ev) = level.events.get_mut(index) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.strong("Event");
        ui.checkbox(&mut ev.once, "only once");
        remove = ui.button("Remove event").clicked();
    });

    let id = egui::Id::unique(("event", state.sel.level, cell));
    script::editor(ui, lists, &mut ev.actions, id);

    if remove {
        level.events.remove(index);
        state.commit();
    }
}
