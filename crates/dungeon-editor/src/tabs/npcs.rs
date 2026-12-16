//! The People tab: who a person is, where they stand, what they say and do, a simulator to
//! try the conversation, the sprite, and an overview of the quest flags.

use std::collections::BTreeMap;

use dungeon_core::model::{Cell, Npc, ScriptAt};
use dungeon_core::script::talk::{Talk, Wait};
use dungeon_core::validate::Tab;
use game_toolkit::prelude::egui;

use super::kinds::{self, KindUi};
use crate::state::State;
use crate::textures::Textures;
use crate::widgets::script::{self, Lists};
use crate::widgets::{drag_u8, drag_u16, upper_text};

/// The interface state of the People tab.
#[derive(Default)]
pub struct NpcsUi {
    /// The parts that the kind tabs share.
    kind: KindUi,
    /// The conversation simulator and the id of the person it belongs to.
    sim: Option<(String, Talk)>,
    /// The flag names being edited, by the flag they rename.
    flag_edit: BTreeMap<String, String>,
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, nui: &mut NpcsUi) {
    egui::Panel::left("npcs_list")
        .resizable(true)
        .default_size(240.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                kinds::list::<Npc>(ui, state, tex, &mut nui.kind, "People");
                ui.weak("People stand in the way and talk when the hero walks into them.");
            });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(i) = kinds::selected::<Npc>(state) {
                person(ui, state, nui, i);
            } else {
                ui.label("No people yet. Add one, then place it in a level.");
            }

            ui.separator();
            flags(ui, state, nui);
        });
    });
}

/// The form of person `i`.
fn person(ui: &mut egui::Ui, state: &mut State, nui: &mut NpcsUi, i: usize) {
    kinds::status(ui, &nui.kind);
    ui.columns(2, |cols| {
        let [left, right] = cols else {
            return;
        };

        who(left, state, &mut nui.kind, i);
        simulator(right, state, nui, i);
    });
    ui.separator();
    ui.strong("What they say and do");
    ui.weak(
        "SAY shows a page and waits. ASK offers YES and NO. IF tests flags, items, keys or gold.",
    );
    let cell = placements(state, i)
        .first()
        .map_or(Cell::new(1, 1), |p| p.1);
    let lists = Lists::of(&state.project, cell);
    if let Some(n) = state.project.npcs.get_mut(i) {
        script::editor(ui, &lists, &mut n.talk, egui::Id::unique(("talk", i)));
    }

    ui.separator();
    let id = state
        .project
        .npcs
        .get(i)
        .map(|n| n.id.clone())
        .unwrap_or_default();
    kinds::sprite_editor(ui, state, &mut nui.kind.pixel, &id, &id, |p| {
        p.npcs.get_mut(i).map(|n| &mut n.sprite)
    });
}

/// The levels and cells where person `i` stands, as level index and cell.
fn placements(state: &State, i: usize) -> Vec<(usize, Cell)> {
    let Some(n) = state.project.npcs.get(i) else {
        return Vec::new();
    };

    let p = &state.project;
    p.levels
        .iter()
        .enumerate()
        .flat_map(|(li, l)| {
            l.objects
                .iter()
                .filter(|o| o.kind == n.id)
                .map(move |o| (li, Cell::new(o.x, o.y)))
        })
        .collect()
}

/// The id, name, size and the places where the person stands.
fn who(ui: &mut egui::Ui, state: &mut State, kui: &mut KindUi, i: usize) {
    let sizes = kinds::sizes(&state.project);
    kinds::id_field::<Npc>(ui, state, kui, i);
    egui::Grid::new("npc_who").num_columns(2).show(ui, |ui| {
        let Some(n) = state.project.npcs.get_mut(i) else {
            return;
        };

        ui.label("Name");
        let mut changed = upper_text(ui, &mut n.name, 140.0).lost_focus();
        ui.end_row();
        changed |= kinds::size_combo(ui, &sizes, &mut n.size);
        ui.end_row();
        if changed {
            state.commit();
        }
    });

    ui.strong("Where they stand");
    let places = placements(state, i);
    if places.is_empty() {
        ui.weak("Not placed yet: place them on the Levels tab.");
    }

    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        for (li, cell) in places {
            let name = state.project.levels.get(li).map_or("?", |l| l.id.as_str());
            if ui
                .small_button(format!("{name} {},{}", cell.x, cell.y))
                .clicked()
            {
                go = Some((li, cell));
            }
        }
    });

    if let Some((li, cell)) = go {
        go_to_cell(state, li, cell);
    }
}

/// Show the cell `cell` of level `li` on the Levels tab.
fn go_to_cell(state: &mut State, li: usize, cell: Cell) {
    state.tab = Tab::Levels;
    state.sel.level = li;
    state.sel.cell = Some(cell);
}

/// The conversation simulator: the message box, the answer buttons, the hero state and
/// the log.
fn simulator(ui: &mut egui::Ui, state: &State, nui: &mut NpcsUi, i: usize) {
    let p = &state.project;
    let Some(n) = p.npcs.get(i) else {
        return;
    };

    if nui.sim.as_ref().is_none_or(|(id, _)| *id != n.id) {
        nui.sim = Some((n.id.clone(), Talk::new(p)));
    }

    let Some((_, talk)) = nui.sim.as_mut() else {
        return;
    };

    ui.strong("Try the conversation");
    message_box(ui, &talk.text);
    let mut reset = false;
    ui.horizontal(|ui| {
        match talk.wait {
            Wait::YesNo => {
                if ui.button("YES").clicked() {
                    talk.answer(true);
                } else if ui.button("NO").clicked() {
                    talk.answer(false);
                }
            }
            Wait::Next => {
                if ui.button("NEXT").clicked() {
                    talk.next();
                }
            }
            Wait::Done => {
                let label = if talk.log.is_empty() {
                    format!("Talk to {}", n.name)
                } else {
                    "Talk again".into()
                };
                if ui.button(label).clicked() {
                    talk.start(&n.name, &n.talk);
                }
            }
        }

        reset = ui.small_button("Reset").clicked();
    });

    hero_state(ui, state, talk);
    log(ui, talk);
    if reset {
        nui.sim = None;
    }
}

/// The two-line message box of the game.
fn message_box(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(16, 16, 40))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_min_size(egui::vec2(300.0, 36.0));
            ui.label(
                egui::RichText::new(text.replace('|', "\n"))
                    .monospace()
                    .color(egui::Color32::WHITE),
            );
        });
}

/// The hero state that the simulator uses: flags, items, keys and gold.
fn hero_state(ui: &mut egui::Ui, state: &State, talk: &mut Talk) {
    let st = &mut talk.state;
    let flags: Vec<String> = state.project.flag_uses().into_keys().collect();
    ui.horizontal_wrapped(|ui| {
        ui.label("Quest flags");
        if flags.is_empty() {
            ui.weak("none yet");
        }

        for f in flags {
            let mut on = st.flags.contains(&f);
            if ui.checkbox(&mut on, &f).changed() {
                if on {
                    st.flags.insert(f);
                } else {
                    st.flags.remove(&f);
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Carrying");
        for (id, n) in &mut st.items {
            ui.label(id.as_str());
            drag_u8(ui, n, 0..=99);
        }

        ui.label("Keys");
        drag_u8(ui, &mut st.keys, 0..=99);
        ui.label("Gold");
        drag_u16(ui, &mut st.gold, 0..=u16::MAX);
    });
}

/// The last lines of the simulator log.
fn log(ui: &mut egui::Ui, talk: &Talk) {
    if talk.log.is_empty() {
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("talk_log")
        .max_height(140.0)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for line in &talk.log {
                ui.monospace(line);
            }
        });
}

/// The quest flags: each flag with the scripts that set and test it, and a rename field.
fn flags(ui: &mut egui::Ui, state: &mut State, nui: &mut NpcsUi) {
    let uses = state.project.flag_uses();
    ui.strong(format!(
        "Quest flags ({}/{})",
        uses.len(),
        state.project.limits.flags
    ));
    ui.weak("Any script can set, clear or test a flag. Rename one here and every script follows.");
    let mut rename = None;
    let mut jump = None;
    egui::Grid::new("flags")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.strong("flag");
            ui.strong("set or cleared by");
            ui.strong("tested by");
            ui.end_row();
            for (flag, u) in &uses {
                let buf = nui
                    .flag_edit
                    .entry(flag.clone())
                    .or_insert_with(|| flag.clone());
                let r = ui.add(egui::TextEdit::singleline(buf).desired_width(140.0));
                if r.lost_focus() {
                    let new = clean_flag(buf);
                    flag.clone_into(buf);
                    if !new.is_empty() && new != *flag {
                        rename = Some((flag.clone(), new));
                    }
                }

                for list in [&u.set, &u.test] {
                    ui.horizontal_wrapped(|ui| {
                        if list.is_empty() {
                            ui.weak("never");
                        }

                        for at in list {
                            if ui.link(state.project.script_label(at)).clicked() {
                                jump = Some(at.clone());
                            }
                        }
                    });
                }

                ui.end_row();
            }
        });

    if let Some((old, new)) = rename {
        state.project.rename_flag(&old, &new);
        nui.flag_edit.clear();
        state.commit();
    }

    if let Some(at) = jump {
        go_to_script(state, &at);
    }
}

/// A flag name as the game takes it: uppercase letters, digits and `_`.
fn clean_flag(text: &str) -> String {
    text.trim()
        .to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Show the script at `at`: the person on this tab, or the event on the Levels tab.
fn go_to_script(state: &mut State, at: &ScriptAt) {
    match at {
        ScriptAt::Npc(id) => state.sel.id = Some(id.clone()),
        ScriptAt::Event(li, cell) => go_to_cell(state, *li, *cell),
    }
}
