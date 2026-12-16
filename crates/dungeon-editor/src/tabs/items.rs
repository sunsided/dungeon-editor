//! The Items tab: weapons, armour, consumables and the battle loot.

use dungeon_core::model::{Consumable, Gear, Project, free_id};
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::widgets::{drag_u8, drag_u16, id_combo, id_edit, message_text, upper_text};

/// The interface state of the Items tab.
#[derive(Default)]
pub struct ItemsUi {
    /// The consumable being renamed, and the text typed so far.
    rename: Option<(usize, Option<String>)>,
    /// The last refused change, for the user.
    status: Option<String>,
}

/// Which gear list a table edits.
#[derive(Clone, Copy)]
enum GearKind {
    /// The weapons, which add to attack.
    Weapons,
    /// The armour, which adds to defence.
    Armors,
}

impl GearKind {
    /// The gear list in `p`, to change.
    fn list(self, p: &mut Project) -> &mut Vec<Gear> {
        match self {
            Self::Weapons => &mut p.weapons,
            Self::Armors => &mut p.armors,
        }
    }

    /// The most entries the list can have.
    fn max(self, p: &Project) -> usize {
        usize::from(match self {
            Self::Weapons => p.limits.weapons,
            Self::Armors => p.limits.armors,
        })
    }

    /// The shop stock of this list in each level, to change.
    fn stocks(self, p: &mut Project) -> impl Iterator<Item = &mut u8> {
        p.levels
            .iter_mut()
            .filter_map(|l| l.shop.as_mut())
            .map(move |s| match self {
                Self::Weapons => &mut s.weapons,
                Self::Armors => &mut s.armors,
            })
    }
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, iui: &mut ItemsUi) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        if let Some(s) = &iui.status {
            ui.colored_label(egui::Color32::LIGHT_RED, s);
        }

        ui.columns(2, |cols| {
            let [left, right] = cols else {
                return;
            };

            gear(left, state, GearKind::Weapons, "Weapons", "attack +");
            left.separator();
            gear(left, state, GearKind::Armors, "Armour", "defence +");
            consumables(right, state, iui);
            right.separator();
            loot(right, state);
        });
    });
}

/// A gear table: name, bonus and price per row, with move up, remove and add.
fn gear(ui: &mut egui::Ui, state: &mut State, kind: GearKind, title: &str, bonus: &str) {
    ui.heading(title);
    let max = kind.max(&state.project);
    let list = kind.list(&mut state.project);
    let len = list.len();
    let mut up = None;
    let mut remove = None;
    egui::Grid::new(title)
        .num_columns(5)
        .striped(true)
        .show(ui, |ui| {
            for h in ["#", "name", bonus, "price", ""] {
                ui.strong(h);
            }

            ui.end_row();
            for (i, g) in list.iter_mut().enumerate() {
                ui.label(if i == 0 {
                    "start".to_owned()
                } else {
                    i.to_string()
                });
                upper_text(ui, &mut g.name, 120.0);
                drag_u8(ui, &mut g.bonus, 0..=255);
                drag_u16(ui, &mut g.price, 0..=u16::MAX);
                ui.horizontal(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                        up = Some(i);
                    }

                    if ui.add_enabled(len > 1, egui::Button::new("x")).clicked() {
                        remove = Some(i);
                    }
                });
                ui.end_row();
            }
        });

    let add = ui
        .add_enabled(len < max, egui::Button::new("Add"))
        .clicked();
    ui.weak("Shops sell the next one up, as far as their stock allows.");
    gear_change(state, kind, up, remove, add);
}

/// Apply a move up, a removal or an addition to a gear list.
fn gear_change(
    state: &mut State,
    kind: GearKind,
    up: Option<usize>,
    remove: Option<usize>,
    add: bool,
) {
    let p = &mut state.project;
    let list = kind.list(p);
    if let Some(i) = up.filter(|&i| i > 0 && i < list.len()) {
        list.swap(i - 1, i);
    } else if let Some(i) = remove.filter(|&i| i < list.len() && list.len() > 1) {
        list.remove(i);
        let top = u8::try_from(list.len().saturating_sub(1)).unwrap_or(u8::MAX);
        for stock in kind.stocks(p) {
            *stock = (*stock).min(top);
        }
    } else if add && let Some(l) = list.last() {
        let name = match kind {
            GearKind::Weapons => "NEW BLADE",
            GearKind::Armors => "NEW ARMOR",
        };
        let price = if l.price == 0 {
            50
        } else {
            l.price.saturating_mul(2)
        };
        let g = Gear {
            name: name.into(),
            bonus: l.bonus.saturating_add(2),
            price,
        };
        list.push(g);
    } else {
        return;
    }

    state.commit();
}

/// The consumables, one card each, with add and delete.
fn consumables(ui: &mut egui::Ui, state: &mut State, iui: &mut ItemsUi) {
    let max = usize::from(state.project.limits.consumables);
    let len = state.project.consumables.len();
    ui.heading(format!("Consumables ({len}/{max})"));
    let sounds: Vec<String> = state.project.sounds.iter().map(|s| s.id.clone()).collect();
    let mut delete = None;
    for i in 0..len {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            consumable_name(ui, state, iui, i);
            if let Some(c) = state.project.consumables.get_mut(i) {
                consumable(ui, c, &sounds, i);
            }

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(len > 1, egui::Button::new("Delete"))
                    .clicked()
                {
                    delete = Some(i);
                }

                if i == 0 {
                    ui.weak("the hero drinks the first one with UP on the map");
                }
            });
        });
    }

    if ui
        .add_enabled(len < max, egui::Button::new("Add consumable"))
        .clicked()
    {
        add_consumable(state);
    }

    if let Some(i) = delete {
        delete_consumable(state, iui, i);
    }
}

/// The name field of consumable `i`. A rename reaches every script, shop and the loot.
fn consumable_name(ui: &mut egui::Ui, state: &mut State, iui: &mut ItemsUi, i: usize) {
    let Some(current) = state.project.consumables.get(i).map(|c| c.id.clone()) else {
        return;
    };

    let mut buf = take_buffer(&mut iui.rename, i);
    let new = id_edit(ui, &mut buf, &current);
    if buf.is_some() {
        iui.rename = Some((i, buf));
    }

    let Some(new) = new else {
        return;
    };

    if state.project.consumables.iter().any(|c| c.id == new) {
        iui.status = Some(format!("{new} is already taken."));
        return;
    }

    state.project.rename_item(&current, &new);
    iui.status = None;
    state.commit();
}

/// Take the rename buffer when it belongs to card `i`. The buffer of another card stays.
fn take_buffer(slot: &mut Option<(usize, Option<String>)>, i: usize) -> Option<String> {
    match slot.take() {
        Some((at, b)) if at == i => b,
        other => {
            *slot = other;
            None
        }
    }
}

/// The fields of one consumable, without its name.
fn consumable(ui: &mut egui::Ui, c: &mut Consumable, sounds: &[String], i: usize) {
    egui::Grid::new(("consumable", i))
        .num_columns(4)
        .show(ui, |ui| {
            ui.label("HUD label");
            upper_text(ui, &mut c.hud, 50.0);
            ui.label("Price");
            drag_u16(ui, &mut c.price, 0..=u16::MAX);
            ui.end_row();
            ui.label("Restores HP");
            drag_u8(ui, &mut c.hp, 0..=99).on_hover_text("99 = all");
            ui.label("Restores MP");
            drag_u8(ui, &mut c.mp, 0..=99).on_hover_text("99 = all");
            ui.end_row();
            ui.label("You start with");
            drag_u8(ui, &mut c.start, 0..=99);
            ui.label("Sound");
            id_combo(ui, ("consumable_sound", i), &mut c.sound, sounds);
            ui.end_row();
        });
    ui.horizontal(|ui| {
        ui.label("When used");
        message_text(ui, &mut c.use_text, 260.0);
    });
}

/// Add a consumable with the defaults of the original editor.
fn add_consumable(state: &mut State) {
    let p = &mut state.project;
    let id = free_id("TONIC", p.consumables.iter().map(|c| c.id.as_str()));
    let sound = p
        .sounds
        .iter()
        .find(|s| s.id == "MAGIC")
        .or_else(|| p.sounds.first());
    let c = Consumable {
        id,
        hud: "TON".into(),
        hp: 10,
        mp: 5,
        price: 15,
        start: 0,
        sound: sound.map_or_else(String::new, |s| s.id.clone()),
        use_text: "YOU DRINK A TONIC.".into(),
    };
    p.consumables.push(c);
    state.commit();
}

/// Delete consumable `i`, unless a script, a shop or the loot uses it.
fn delete_consumable(state: &mut State, iui: &mut ItemsUi, i: usize) {
    let Some(id) = state.project.consumables.get(i).map(|c| c.id.clone()) else {
        return;
    };

    let users = state.project.item_users(&id);
    if users.is_empty() {
        state.project.consumables.remove(i);
        iui.rename = None;
        iui.status = None;
        state.commit();
    } else {
        iui.status = Some(format!("{id} is used by {}.", users.join(", ")));
    }
}

/// The battle loot: the item and the chance.
fn loot(ui: &mut egui::Ui, state: &mut State) {
    ui.heading("Battle loot");
    let ids: Vec<String> = state
        .project
        .consumables
        .iter()
        .map(|c| c.id.clone())
        .collect();
    let l = &mut state.project.loot;
    ui.horizontal_wrapped(|ui| {
        ui.label("After a won battle, 1 in");
        drag_u8(ui, &mut l.one_in, 1..=255);
        ui.label("chance to find a");
        id_combo(ui, "loot_item", &mut l.item, &ids);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cards before the one being renamed do not take its buffer.
    #[test]
    fn rename_buffer_stays_with_its_card() {
        let mut slot = Some((2, Some("ELIX".to_owned())));
        assert_eq!(take_buffer(&mut slot, 0), None);
        assert_eq!(take_buffer(&mut slot, 1), None);
        assert_eq!(take_buffer(&mut slot, 2), Some("ELIX".to_owned()));
        assert_eq!(slot, None);
    }
}
