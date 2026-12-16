//! The left panel of the Levels tab: the level list, level settings and the shop.

use dungeon_core::model::{Project, Shop};
use dungeon_core::script::Action;
use game_toolkit::prelude::egui;

use super::{LevelsUi, blank_level};
use crate::state::State;
use crate::widgets::{drag_u16, id_combo, upper_text, with_count};

/// What a level list button asks for.
#[derive(Clone, Copy)]
enum ListOp {
    /// Add a new blank level.
    Add,
    /// Copy the selected level.
    Duplicate,
    /// Delete the selected level.
    Delete,
    /// Move the selected level up.
    Up,
    /// Move the selected level down.
    Down,
}

/// The panel for a project without levels.
pub fn empty(ui: &mut egui::Ui, state: &mut State) {
    ui.label("This game has no levels.");
    if ui.button("Add a level").clicked() {
        let size = state.project.limits.map_size;
        let level = blank_level(&state.project, "LEVEL1".into(), size);
        state.project.levels.push(level);
        state.commit();
    }
}

/// Draw the left panel.
pub fn show(ui: &mut egui::Ui, state: &mut State, lui: &mut LevelsUi) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Levels");
        level_list(ui, state, lui);
        ui.separator();
        settings(ui, state, lui);
        ui.separator();
        shop(ui, state);
    });
}

/// The list of levels with add, copy, delete and move buttons.
fn level_list(ui: &mut egui::Ui, state: &mut State, lui: &mut LevelsUi) {
    for (i, level) in state.project.levels.iter().enumerate() {
        let n = state
            .problems
            .iter()
            .filter(|d| d.loc.level.as_deref() == Some(level.id.as_str()))
            .count();
        let label = with_count(&format!("{} · {}", level.id, level.name), n);
        if ui.selectable_label(state.sel.level == i, label).clicked() {
            state.sel.level = i;
            state.sel.cell = None;
            lui.id_edit = None;
        }
    }

    let mut op = None;
    ui.horizontal(|ui| {
        let max = usize::from(state.project.limits.levels);
        let room = state.project.levels.len() < max;
        if ui
            .add_enabled(room, egui::Button::new("Add"))
            .on_hover_text("New level")
            .clicked()
        {
            op = Some(ListOp::Add);
        }

        if ui
            .add_enabled(room, egui::Button::new("Copy"))
            .on_hover_text("Copy level")
            .clicked()
        {
            op = Some(ListOp::Duplicate);
        }

        if ui.button("Delete").on_hover_text("Delete level").clicked() {
            op = Some(ListOp::Delete);
        }

        if ui.button("Up").on_hover_text("Move up").clicked() {
            op = Some(ListOp::Up);
        }

        if ui.button("Down").on_hover_text("Move down").clicked() {
            op = Some(ListOp::Down);
        }
    });

    if let Some(op) = op {
        apply(state, op);
        lui.id_edit = None;
    }
}

/// Apply a level list operation and commit it.
fn apply(state: &mut State, op: ListOp) {
    let p = &mut state.project;
    let i = state.sel.level;

    match op {
        ListOp::Add => {
            let id = free_id(p, "LEVEL");
            let level = blank_level(p, id, p.limits.map_size);
            p.levels.push(level);
            state.sel.level = p.levels.len() - 1;
        }
        ListOp::Duplicate => {
            if let Some(mut copy) = p.levels.get(i).cloned() {
                copy.id = free_id(p, &copy.id);
                p.levels.insert(i + 1, copy);
                state.sel.level = i + 1;
            }
        }
        ListOp::Delete if p.levels.len() > 1 => {
            p.levels.remove(i);
        }
        ListOp::Up if i > 0 => {
            p.levels.swap(i, i - 1);
            state.sel.level = i - 1;
        }
        ListOp::Down if i + 1 < p.levels.len() => {
            p.levels.swap(i, i + 1);
            state.sel.level = i + 1;
        }
        _ => return,
    }

    state.sel.cell = None;
    state.commit();
}

/// An id that starts with `base` and that no level has yet.
fn free_id(p: &Project, base: &str) -> String {
    let stem: String = base
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .to_owned();
    let tries = p.levels.len() + 1;
    (1..=tries)
        .map(|n| format!("{stem}{n}"))
        .find(|id| p.level(id).is_none())
        .unwrap_or(stem)
}

/// The settings of the selected level: id, name, texture set, palette and song.
fn settings(ui: &mut egui::Ui, state: &mut State, lui: &mut LevelsUi) {
    let themes: Vec<String> = state.project.themes.iter().map(|t| t.id.clone()).collect();
    let palettes: Vec<String> = state
        .project
        .palettes
        .iter()
        .map(|t| t.id.clone())
        .collect();
    let songs: Vec<String> = state.project.songs.iter().map(|t| t.id.clone()).collect();
    let i = state.sel.level;

    id_field(ui, state, lui);
    let Some(level) = state.project.levels.get_mut(i) else {
        return;
    };

    egui::Grid::new("level_settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Name");
            upper_text(ui, &mut level.name, 150.0);
            ui.end_row();
            ui.label("Texture set");
            id_combo(ui, "lvl_theme", &mut level.theme, &themes);
            ui.end_row();
            ui.label("Palette");
            id_combo(ui, "lvl_pal", &mut level.palette, &palettes);
            ui.end_row();
            ui.label("Music");
            id_combo(ui, "lvl_song", &mut level.music, &songs);
            ui.end_row();
        });

    if ui.button("Generate map…").clicked() {
        lui.generate.open = true;
    }
}

/// The level id field. A new id is applied, with all references, when the field loses focus.
fn id_field(ui: &mut egui::Ui, state: &mut State, lui: &mut LevelsUi) {
    let i = state.sel.level;
    let Some(current) = state.project.levels.get(i).map(|l| l.id.clone()) else {
        return;
    };

    let buf = lui.id_edit.get_or_insert_with(|| current.clone());
    let r = ui.horizontal(|ui| {
        ui.label("Id");
        upper_text(ui, buf, 120.0)
    });

    if r.inner.lost_focus() {
        let new = buf.clone();
        lui.id_edit = None;
        if new != current && !new.is_empty() && state.project.level(&new).is_none() {
            rename_level(&mut state.project, &current, &new);
            state.commit();
        }
    }
}

/// Rename the level `old` to `new`, with the start and every `STAIRS` that leads to it.
fn rename_level(p: &mut Project, old: &str, new: &str) {
    for level in &mut p.levels {
        if level.id == old {
            new.clone_into(&mut level.id);
        }

        for e in &mut level.events {
            rename_in(&mut e.actions, old, new);
        }
    }

    for npc in &mut p.npcs {
        rename_in(&mut npc.talk, old, new);
    }

    if p.start.level == old {
        new.clone_into(&mut p.start.level);
    }
}

/// Rename `STAIRS` targets in a script, nested lists included.
///
/// The recursion depth is the nesting depth of the script, which the importer and the
/// script editor bound.
fn rename_in(actions: &mut [Action], old: &str, new: &str) {
    for a in actions {
        match a {
            Action::Stairs { level, .. } if level == old => new.clone_into(level),
            Action::If {
                then, otherwise, ..
            } => {
                rename_in(then, old, new);
                rename_in(otherwise, old, new);
            }
            Action::Ask { yes, no, .. } => {
                rename_in(yes, old, new);
                rename_in(no, old, new);
            }
            _ => {}
        }
    }
}

/// The shop of the selected level.
fn shop(ui: &mut egui::Ui, state: &mut State) {
    let weapons: Vec<String> = state
        .project
        .weapons
        .iter()
        .map(|w| w.name.clone())
        .collect();
    let armors: Vec<String> = state
        .project
        .armors
        .iter()
        .map(|w| w.name.clone())
        .collect();
    let goods: Vec<String> = state
        .project
        .consumables
        .iter()
        .map(|c| c.id.clone())
        .collect();
    let Some(level) = state.project.levels.get_mut(state.sel.level) else {
        return;
    };

    ui.heading("Shop");
    let mut has = level.shop.is_some();
    if ui
        .checkbox(&mut has, "This level has a shop and an inn")
        .changed()
    {
        level.shop = has.then(|| Shop {
            weapons: 0,
            armors: 0,
            goods: goods.first().cloned().into_iter().collect(),
            inn: 10,
        });
    }

    let Some(shop) = &mut level.shop else {
        return;
    };

    egui::Grid::new("shop").num_columns(2).show(ui, |ui| {
        ui.label("Weapons up to");
        index_combo(ui, "shop_w", &mut shop.weapons, &weapons);
        ui.end_row();
        ui.label("Armours up to");
        index_combo(ui, "shop_a", &mut shop.armors, &armors);
        ui.end_row();
        ui.label("Inn price");
        drag_u16(ui, &mut shop.inn, 0..=9999);
        ui.end_row();
    });

    ui.label("Goods");
    for g in &goods {
        let mut on = shop.goods.contains(g);
        if ui.checkbox(&mut on, g).changed() {
            if on {
                shop.goods.push(g.clone());
            } else {
                shop.goods.retain(|x| x != g);
            }
        }
    }
}

/// A combo box that picks an index into `names`.
fn index_combo(ui: &mut egui::Ui, salt: &str, value: &mut u8, names: &[String]) {
    let shown = names.get(usize::from(*value)).map_or("?", String::as_str);
    egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                if let Ok(i) = u8::try_from(i) {
                    ui.selectable_value(value, i, n);
                }
            }
        });
}
