//! The open cell types of a set: map character, floor, ceiling or sky, and the cell that
//! opened doors and secret walls become.

use dungeon_core::model::Theme;
use game_toolkit::prelude::egui;

use super::{ThemesUi, char_field, rechar};
use crate::state::State;

/// Draw the open cell table and the "opened doors become" choice of set `ti`.
pub fn show(ui: &mut egui::Ui, state: &mut State, tui: &mut ThemesUi, ti: usize) {
    let Some(theme) = state.project.themes.get(ti).cloned() else {
        return;
    };

    ui.strong("Open cell types");
    ui.label(
        egui::RichText::new("Each open map character pairs a floor with a ceiling or open sky.")
            .weak(),
    );
    egui::Grid::new("open_cells").striped(true).show(ui, |ui| {
        for h in ["map char", "floor", "ceiling", "cells using it", ""] {
            ui.strong(h);
        }

        ui.end_row();
        for (oi, o) in theme.opens.iter().enumerate() {
            row(ui, state, tui, ti, &theme, oi, o.ch);
            ui.end_row();
        }
    });

    open_as(ui, state, ti, &theme);
}

/// One row of the table: open cell type `oi` with the character `ch`.
fn row(
    ui: &mut egui::Ui,
    state: &mut State,
    tui: &mut ThemesUi,
    ti: usize,
    theme: &Theme,
    oi: usize,
    ch: char,
) {
    if let Some(new) = char_field(ui, theme, ch, ("open", oi), &mut tui.status) {
        rechar(state, ti, ch, new, |t| {
            if let Some(o) = t.opens.get_mut(oi) {
                o.ch = new;
            }
        });
    }

    let flats: Vec<String> = theme.flats.iter().map(|f| f.name.clone()).collect();
    let mut changed = false;
    if let Some(o) = state
        .project
        .themes
        .get_mut(ti)
        .and_then(|t| t.opens.get_mut(oi))
    {
        changed |= crate::widgets::id_combo(ui, ("floor", oi), &mut o.floor, &flats);
        egui::ComboBox::from_id_salt(("ceil", oi))
            .selected_text(o.ceil.as_deref().unwrap_or("open sky"))
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut o.ceil, None, "open sky").changed();
                for f in &flats {
                    changed |= ui
                        .selectable_value(&mut o.ceil, Some(f.clone()), f)
                        .changed();
                }
            });
    }

    let n = state.project.char_use(&theme.id, ch);
    ui.label(n.to_string());
    if theme.opens.len() > 1 && ui.small_button("x").on_hover_text("Remove").clicked() {
        if n > 0 {
            tui.status = Some(format!(
                "'{ch}' is used in {n} map cells: paint them over first."
            ));
        } else if theme.open_as == ch {
            tui.status = Some("Opened doors turn into this one: pick another below first.".into());
        } else {
            state.project.themes.get_mut(ti).map(|t| t.opens.remove(oi));
            changed = true;
        }
    }

    if changed {
        state.commit();
    }
}

/// The choice of the open cell that opened doors and secret walls become.
fn open_as(ui: &mut egui::Ui, state: &mut State, ti: usize, theme: &Theme) {
    let Some(t) = state.project.themes.get_mut(ti) else {
        return;
    };

    let name = |ch: char| {
        theme.opens.iter().find(|o| o.ch == ch).map_or_else(
            || format!("'{ch}'"),
            |o| {
                format!(
                    "'{}'  {} / {}",
                    o.ch,
                    o.floor,
                    o.ceil.as_deref().unwrap_or("sky")
                )
            },
        )
    };
    let before = t.open_as;
    ui.horizontal(|ui| {
        ui.label("Opened doors and secret walls become");
        egui::ComboBox::from_id_salt("open_as")
            .selected_text(name(t.open_as))
            .show_ui(ui, |ui| {
                for o in &theme.opens {
                    ui.selectable_value(&mut t.open_as, o.ch, name(o.ch));
                }
            });
    });

    if t.open_as != before {
        state.commit();
    }
}
