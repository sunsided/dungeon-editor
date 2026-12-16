//! The Monsters tab: the idle and attack frames, the generated hit flash, the battle stats,
//! the battle texts and the special attack.

use dungeon_core::model::{Monster, Spell, SpellArmor};
use dungeon_core::paint;
use game_toolkit::prelude::egui;

use super::kinds::{self, KindUi};
use crate::state::State;
use crate::textures::Textures;
use crate::widgets::{drag_u8, upper_text};

/// The interface state of the Monsters tab.
#[derive(Default)]
pub struct MonstersUi {
    /// The parts that the kind tabs share.
    kind: KindUi,
    /// The sprite editor shows the attack frame, not the idle frame.
    strike: bool,
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, mui: &mut MonstersUi) {
    egui::Panel::left("monsters_list")
        .resizable(true)
        .default_size(240.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                kinds::list::<Monster>(ui, state, tex, &mut mui.kind, "Monsters");
            });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        let Some(i) = kinds::selected::<Monster>(state) else {
            ui.label("No monsters yet. Add one, then place it in a level.");
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            kinds::status(ui, &mui.kind);
            header(ui, state, &mut mui.kind, i);
            ui.separator();
            stats(ui, state, i);
            ui.separator();
            texts(ui, state, i);
            ui.separator();
            spell(ui, state, i);
            ui.separator();
            frames(ui, state, tex, mui, i);
        });
    });
}

/// The id, the names and the size.
fn header(ui: &mut egui::Ui, state: &mut State, kui: &mut KindUi, i: usize) {
    let sizes = kinds::sizes(&state.project);
    kinds::id_field::<Monster>(ui, state, kui, i);
    egui::Grid::new("monster_head")
        .num_columns(2)
        .show(ui, |ui| {
            let Some(m) = state.project.monsters.get_mut(i) else {
                return;
            };

            let mut changed = false;
            for (label, value) in [
                ("Name", &mut m.name),
                ("Plural", &mut m.plural),
                ("Group", &mut m.group),
            ] {
                ui.label(label);
                changed |= upper_text(ui, value, 160.0).lost_focus();
                ui.end_row();
            }

            changed |= kinds::size_combo(ui, &sizes, &mut m.size);
            ui.end_row();
            if changed {
                state.commit();
            }
        });
}

/// The battle stats and the flags.
fn stats(ui: &mut egui::Ui, state: &mut State, i: usize) {
    let Some(m) = state.project.monsters.get_mut(i) else {
        return;
    };

    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for (label, value) in [
            ("HP", &mut m.hp),
            ("Attack", &mut m.atk),
            ("Defence", &mut m.df),
            ("XP", &mut m.xp),
            ("Gold", &mut m.gold),
        ] {
            ui.label(label);
            changed |= drag_u8(ui, value, 0..=255).changed();
        }

        ui.label("Flee %");
        changed |= drag_u8(ui, &mut m.run, 0..=100).changed();
    });
    ui.horizontal(|ui| {
        changed |= ui
            .checkbox(&mut m.boss, "Boss: the hero cannot flee")
            .changed();
        changed |= ui.checkbox(&mut m.fire_weak, "Weak to FIRE").changed();
    });

    if changed {
        state.touch();
    }
}

/// The battle texts with a sample of how the game shows them.
fn texts(ui: &mut egui::Ui, state: &mut State, i: usize) {
    let Some(m) = state.project.monsters.get_mut(i) else {
        return;
    };

    let mut changed = false;
    egui::Grid::new("monster_texts")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("When it attacks");
            changed |= upper_text(ui, &mut m.attack, 260.0).lost_focus();
            ui.end_row();
            ui.label("When it dies");
            changed |= upper_text(ui, &mut m.death, 260.0).lost_focus();
            ui.end_row();
        });
    ui.weak(format!(
        "{} 3 {}  ·  {}  ·  THE {}{}",
        m.group, m.plural, m.attack, m.name, m.death
    ));

    if changed {
        state.commit();
    }
}

/// The special attack: off, or every n turns with its damage, armour rule and text.
fn spell(ui: &mut egui::Ui, state: &mut State, i: usize) {
    let Some(m) = state.project.monsters.get_mut(i) else {
        return;
    };

    let mut on = m.spell.is_some();
    if ui.checkbox(&mut on, "Special attack").changed() {
        m.spell = on.then(|| Spell {
            every: 3,
            dmg: 8,
            rnd: 4,
            armor: SpellArmor::Half,
            text: "BREATHES FIRE|FOR".into(),
        });
        state.commit();
        return;
    }

    let Some(s) = m.spell.as_mut() else {
        return;
    };

    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Every");
        changed |= drag_u8(ui, &mut s.every, 1..=255).changed();
        ui.label("turns, damage");
        changed |= drag_u8(ui, &mut s.dmg, 0..=255).changed();
        ui.label("+ random");
        changed |= drag_u8(ui, &mut s.rnd, 0..=255).changed();
        ui.label("Armour");
        for (v, label) in [
            (SpellArmor::Full, "full"),
            (SpellArmor::Half, "half"),
            (SpellArmor::None, "ignored"),
        ] {
            changed |= ui.radio_value(&mut s.armor, v, label).changed();
        }
    });
    let done = ui
        .horizontal(|ui| {
            ui.label("Text");
            upper_text(ui, &mut s.text, 260.0).lost_focus()
        })
        .inner;

    if done {
        state.commit();
    } else if changed {
        state.touch();
    }
}

/// The frame choice, the hit flash and the sprite editor.
fn frames(
    ui: &mut egui::Ui,
    state: &mut State,
    tex: &mut Textures,
    mui: &mut MonstersUi,
    i: usize,
) {
    let Some(m) = state.project.monsters.get(i) else {
        return;
    };

    let id = m.id.clone();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut mui.strike, false, "Idle");
        ui.selectable_value(&mut mui.strike, true, "Attack");
        if ui.button("Copy idle to attack").clicked()
            && let Some(m) = state.project.monsters.get_mut(i)
        {
            m.strike = m.idle.clone();
            state.commit();
        }

        flash_thumb(ui, state, tex, i);
    });

    let strike = mui.strike;
    let name = format!("{id}_{}", if strike { "attack" } else { "idle" });
    kinds::sprite_editor(ui, state, &mut mui.kind.pixel, &id, &name, |p| {
        p.monsters
            .get_mut(i)
            .map(|m| if strike { &mut m.strike } else { &mut m.idle })
    });
}

/// A small picture of the hit flash that the game makes from the idle frame.
fn flash_thumb(ui: &mut egui::Ui, state: &State, tex: &mut Textures, i: usize) {
    let p = &state.project;
    let Some(m) = p.monsters.get(i) else {
        return;
    };
    let Some(pal) = kinds::palette_for(p, &m.id) else {
        return;
    };

    let flash = paint::flash(&m.idle, &pal);
    let h = tex.get(
        ui.ctx(),
        &format!("flash:{}:{}", m.id, pal.id),
        &flash,
        &pal,
        p.limits.color_max(),
    );
    ui.label("Hit flash");
    ui.add(egui::Image::new(&h).fit_to_exact_size(egui::vec2(32.0, 32.0)));
}
