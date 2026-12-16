//! The Props and Scenery tabs. Both edit a sprite that stands on a cell, whether it blocks
//! the way, and the message when the hero walks into it. A prop can also be a merchant.

use dungeon_core::model::{Decor, Pixels, Prop};
use game_toolkit::prelude::egui;

use super::kinds::{self, Kind, KindUi};
use crate::state::State;
use crate::textures::Textures;
use crate::widgets::message_text;

/// The bump message that a new message starts with.
const DEFAULT_BUMP: &str = "A STRANGE THING";

/// The fields that props and scenery share, to change.
struct Fields<'a> {
    /// The size class id.
    size: &'a mut String,
    /// The thing blocks the way.
    blocks: &'a mut bool,
    /// The message when the hero walks into it.
    bump: &'a mut Option<String>,
    /// The merchant flag. `None` for scenery, which cannot be a merchant.
    shop: Option<&'a mut bool>,
}

/// A kind with the fields of [`Fields`].
trait Object: Kind {
    /// The tab heading.
    const TITLE: &'static str;
    /// The help line under the list.
    const HELP: &'static str;
    /// The fields to change.
    fn fields(&mut self) -> Fields<'_>;
    /// The sprite, to change.
    fn sprite_mut(&mut self) -> &mut Pixels;
}

impl Object for Prop {
    const TITLE: &'static str = "Props";
    const HELP: &'static str =
        "Props stand on a cell as objects. A merchant opens the level's shop.";

    fn fields(&mut self) -> Fields<'_> {
        Fields {
            size: &mut self.size,
            blocks: &mut self.blocks,
            bump: &mut self.bump,
            shop: Some(&mut self.shop),
        }
    }

    fn sprite_mut(&mut self) -> &mut Pixels {
        &mut self.sprite
    }
}

impl Object for Decor {
    const TITLE: &'static str = "Scenery";
    const HELP: &'static str = "Scenery does not count as an object. It cannot talk or trade.";

    fn fields(&mut self) -> Fields<'_> {
        Fields {
            size: &mut self.size,
            blocks: &mut self.blocks,
            bump: &mut self.bump,
            shop: None,
        }
    }

    fn sprite_mut(&mut self) -> &mut Pixels {
        &mut self.sprite
    }
}

/// The interface state of the Props tab and of the Scenery tab.
#[derive(Default)]
pub struct ObjectsUi {
    /// The Props tab.
    props: KindUi,
    /// The Scenery tab.
    decor: KindUi,
}

/// Draw the Props tab.
pub fn show_props(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, oui: &mut ObjectsUi) {
    show::<Prop>(ui, state, tex, &mut oui.props);
}

/// Draw the Scenery tab.
pub fn show_decor(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, oui: &mut ObjectsUi) {
    show::<Decor>(ui, state, tex, &mut oui.decor);
}

/// Draw the tab of kind `K`.
fn show<K: Object>(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, kui: &mut KindUi) {
    egui::Panel::left(K::TITLE)
        .resizable(true)
        .default_size(240.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                kinds::list::<K>(ui, state, tex, kui, K::TITLE);
                ui.weak(K::HELP);
            });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        let Some(i) = kinds::selected::<K>(state) else {
            ui.label("Nothing here yet. Add one, then place it in a level.");
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            kinds::status(ui, kui);
            form::<K>(ui, state, kui, i);
            ui.separator();
            let id = K::all(&state.project)
                .get(i)
                .map(|k| k.id().to_owned())
                .unwrap_or_default();
            kinds::sprite_editor(ui, state, &mut kui.pixel, &id, &id, |p| {
                K::all_mut(p).get_mut(i).map(Object::sprite_mut)
            });
        });
    });
}

/// The id, size, blocking, merchant and bump message of kind `i`.
fn form<K: Object>(ui: &mut egui::Ui, state: &mut State, kui: &mut KindUi, i: usize) {
    let sizes = kinds::sizes(&state.project);
    let users = K::all(&state.project)
        .get(i)
        .map(|k| state.project.kind_users(k.id()).join(", "))
        .unwrap_or_default();
    kinds::id_field::<K>(ui, state, kui, i);
    egui::Grid::new("object_form")
        .num_columns(2)
        .show(ui, |ui| {
            let Some(f) = K::all_mut(&mut state.project)
                .get_mut(i)
                .map(Object::fields)
            else {
                return;
            };

            let changed = fields(ui, &sizes, f);
            ui.label("Placed in");
            ui.label(if users.is_empty() {
                "not placed"
            } else {
                &users
            });
            ui.end_row();
            if changed {
                state.commit();
            }
        });
}

/// The rows of the shared fields. Returns whether a field changed.
fn fields(ui: &mut egui::Ui, sizes: &[String], f: Fields<'_>) -> bool {
    let mut changed = kinds::size_combo(ui, sizes, f.size);
    ui.end_row();
    if let Some(shop) = f.shop {
        ui.label("Merchant");
        if ui.checkbox(shop, "opens the shop of the level").changed() {
            // A merchant stands in the way, so the hero can bump into it.
            *f.blocks |= *shop;
            changed = true;
        }

        ui.end_row();
    }

    ui.label("Solid");
    changed |= ui.checkbox(f.blocks, "blocks the way").changed();
    ui.end_row();
    ui.label("Bump message");
    ui.horizontal(|ui| {
        let mut on = f.bump.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *f.bump = on.then(|| DEFAULT_BUMP.to_owned());
            changed = true;
        }

        if let Some(text) = f.bump.as_mut() {
            changed |= message_text(ui, text, 260.0).lost_focus();
        }
    });
    ui.end_row();
    changed
}
