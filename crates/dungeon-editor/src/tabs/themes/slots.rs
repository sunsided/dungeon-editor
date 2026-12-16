//! The texture slots of a set: thumbnails to choose the texture to edit, map characters,
//! floor and ceiling names, and adding and removing walls, the extra wall and flats.

use dungeon_core::model::{Flat, Pixels, Theme, Wall};
use game_toolkit::prelude::egui;

use super::{ThemesUi, WALL_POOL, char_field, char_is_free, palette_for, rechar};
use crate::state::State;
use crate::textures::Textures;

/// A texture of a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// A plain wall, by index.
    Wall(usize),
    /// The door.
    Door,
    /// The locked door.
    Locked,
    /// The stairs.
    Stairs,
    /// The extra wall.
    Extra,
    /// A floor or ceiling, by index.
    Flat(usize),
    /// The sky.
    Sky,
}

impl Default for Slot {
    fn default() -> Self {
        Self::Wall(0)
    }
}

impl Slot {
    /// All slots of `t`, in display order.
    fn all(t: &Theme) -> Vec<Slot> {
        let mut out: Vec<Slot> = (0..t.walls.len()).map(Slot::Wall).collect();
        out.extend([Slot::Door, Slot::Locked, Slot::Stairs]);
        if t.extra.is_some() {
            out.push(Slot::Extra);
        }

        out.extend((0..t.flats.len()).map(Slot::Flat));
        out.push(Slot::Sky);
        out
    }

    /// The display name of the slot in `t`.
    pub fn label(self, t: &Theme) -> String {
        match self {
            Slot::Wall(i) => format!("Wall {}", i + 1),
            Slot::Door => "Door".into(),
            Slot::Locked => "Locked door".into(),
            Slot::Stairs => "Stairs".into(),
            Slot::Extra => "Extra wall".into(),
            Slot::Flat(i) => t.flats.get(i).map_or_else(String::new, |f| f.name.clone()),
            Slot::Sky => "Sky".into(),
        }
    }

    /// The texture of the slot in `t`.
    fn pixels(self, t: &Theme) -> Option<&Pixels> {
        match self {
            Slot::Wall(i) => t.walls.get(i).map(|w| &w.tex),
            Slot::Door => Some(&t.door),
            Slot::Locked => Some(&t.locked),
            Slot::Stairs => Some(&t.stairs),
            Slot::Extra => t.extra.as_ref().map(|w| &w.tex),
            Slot::Flat(i) => t.flats.get(i).map(|f| &f.tex),
            Slot::Sky => Some(&t.sky),
        }
    }

    /// The texture of the slot in `t`, to edit.
    pub fn pixels_mut(self, t: &mut Theme) -> Option<&mut Pixels> {
        match self {
            Slot::Wall(i) => t.walls.get_mut(i).map(|w| &mut w.tex),
            Slot::Door => Some(&mut t.door),
            Slot::Locked => Some(&mut t.locked),
            Slot::Stairs => Some(&mut t.stairs),
            Slot::Extra => t.extra.as_mut().map(|w| &mut w.tex),
            Slot::Flat(i) => t.flats.get_mut(i).map(|f| &mut f.tex),
            Slot::Sky => Some(&mut t.sky),
        }
    }
}

/// Draw the slots of the set `ti` and the add buttons.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    tex: &mut Textures,
    tui: &mut ThemesUi,
    ti: usize,
) {
    let Some(theme) = state.project.themes.get(ti).cloned() else {
        return;
    };
    let Some(pal) = palette_for(&state.project, &theme.id) else {
        return;
    };

    let max = state.project.limits.color_max();
    ui.strong("Textures");
    ui.horizontal_wrapped(|ui| {
        for slot in Slot::all(&theme) {
            ui.vertical(|ui| {
                let Some(px) = slot.pixels(&theme) else {
                    return;
                };

                let key = format!("theme:{}:{}:{slot:?}", theme.id, pal.id);
                let h = tex.get(ui.ctx(), &key, px, &pal, max);
                let size = if slot == Slot::Sky {
                    egui::vec2(96.0, 36.0)
                } else {
                    egui::vec2(48.0, 48.0)
                };
                let r = ui.add(
                    egui::Image::new(&h)
                        .fit_to_exact_size(size)
                        .sense(egui::Sense::click()),
                );
                if tui.slot == slot {
                    ui.painter().rect_stroke(
                        r.rect,
                        2.0,
                        egui::Stroke::new(2.0, egui::Color32::WHITE),
                        egui::StrokeKind::Outside,
                    );
                }

                if r.clicked() {
                    tui.slot = slot;
                }

                controls(ui, state, tui, ti, &theme, slot);
            });
        }

        add_buttons(ui, state, tui, ti, &theme);
    });
    ui.label(egui::RichText::new(sizes_hint(state)).weak());
}

/// The size hint under the slots.
fn sizes_hint(state: &State) -> String {
    let l = &state.project.limits;
    format!(
        "Walls, doors and stairs are {w}x{w}; floors and ceilings {f}x{f} (they tile); the sky is {sw}x{sh}. A secret wall (X) looks like wall 1.",
        w = l.wall_tex,
        f = l.flat_tex,
        sw = l.sky_w,
        sh = l.sky_h
    )
}

/// The label and the controls under one slot.
fn controls(
    ui: &mut egui::Ui,
    state: &mut State,
    tui: &mut ThemesUi,
    ti: usize,
    theme: &Theme,
    slot: Slot,
) {
    match slot {
        Slot::Wall(i) => {
            ui.label(slot.label(theme));
            let Some(ch) = theme.walls.get(i).map(|w| w.ch) else {
                return;
            };

            ui.horizontal(|ui| {
                if let Some(new) = char_field(ui, theme, ch, ("wall", i), &mut tui.status) {
                    rechar(state, ti, ch, new, |t| set_wall_char(t, i, new));
                }

                if theme.walls.len() > 1 && remove_button(ui, state, tui, theme, ch) {
                    state.project.themes.get_mut(ti).map(|t| t.walls.remove(i));
                    tui.slot = Slot::Wall(0);
                    state.commit();
                }
            });
        }
        Slot::Extra => extra_controls(ui, state, tui, ti, theme),
        Slot::Flat(i) => flat_controls(ui, state, tui, ti, theme, i),
        _ => {
            ui.label(slot.label(theme));
        }
    }
}

/// Set the character of wall `i`.
fn set_wall_char(t: &mut Theme, i: usize, ch: char) {
    if let Some(w) = t.walls.get_mut(i) {
        w.ch = ch;
    }
}

/// A remove button for a texture with the map character `ch`. It refuses while a map uses
/// the character. Returns whether the removal goes ahead.
fn remove_button(
    ui: &mut egui::Ui,
    state: &State,
    tui: &mut ThemesUi,
    theme: &Theme,
    ch: char,
) -> bool {
    if !ui.small_button("x").on_hover_text("Remove").clicked() {
        return false;
    }

    let n = state.project.char_use(&theme.id, ch);
    if n > 0 {
        tui.status = Some(format!(
            "'{ch}' is used in {n} map cells: paint them over first."
        ));
        return false;
    }

    true
}

/// The controls of the extra wall: character and remove.
fn extra_controls(
    ui: &mut egui::Ui,
    state: &mut State,
    tui: &mut ThemesUi,
    ti: usize,
    theme: &Theme,
) {
    ui.label("Extra wall");
    let Some(ch) = theme.extra.as_ref().map(|w| w.ch) else {
        return;
    };

    ui.horizontal(|ui| {
        if let Some(new) = char_field(ui, theme, ch, "extra", &mut tui.status) {
            rechar(state, ti, ch, new, |t| {
                if let Some(e) = &mut t.extra {
                    e.ch = new;
                }
            });
        }

        if remove_button(ui, state, tui, theme, ch) {
            if let Some(t) = state.project.themes.get_mut(ti) {
                t.extra = None;
            }

            tui.slot = Slot::Wall(0);
            state.commit();
        }
    });
}

/// The controls of flat `i`: name and remove.
fn flat_controls(
    ui: &mut egui::Ui,
    state: &mut State,
    tui: &mut ThemesUi,
    ti: usize,
    theme: &Theme,
    i: usize,
) {
    let Some(name) = theme.flats.get(i).map(|f| f.name.clone()) else {
        return;
    };

    ui.horizontal(|ui| {
        let text = match &mut tui.flat_edit {
            Some((j, t)) if *j == i => t,
            _ => &mut tui.flat_edit.insert((i, name.clone())).1,
        };
        let r = ui.add(
            egui::TextEdit::singleline(text)
                .id_salt(("flat", i))
                .desired_width(64.0),
        );
        if r.lost_focus() {
            let new = clean_flat_name(text);
            tui.flat_edit = None;
            rename_flat(state, tui, ti, &name, &new);
        } else if !r.has_focus() && tui.flat_edit.as_ref().is_some_and(|(j, _)| *j == i) {
            tui.flat_edit = None;
        }

        let used = theme
            .opens
            .iter()
            .any(|o| o.floor == name || o.ceil.as_deref() == Some(name.as_str()));
        if theme.flats.len() > 1 && ui.small_button("x").on_hover_text("Remove").clicked() {
            if used {
                tui.status = Some("An open cell type uses it: change that first.".into());
            } else {
                state.project.themes.get_mut(ti).map(|t| t.flats.remove(i));
                tui.slot = Slot::Flat(0);
                state.commit();
            }
        }
    });
}

/// A flat name made of `a-z`, `0-9` and `_` only.
fn clean_flat_name(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
        .collect()
}

/// Rename the flat `old` of set `ti` to `new`, with the open cell types that use it.
fn rename_flat(state: &mut State, tui: &mut ThemesUi, ti: usize, old: &str, new: &str) {
    let Some(t) = state.project.themes.get_mut(ti) else {
        return;
    };

    if new.is_empty() || new == old {
        return;
    }

    if t.flat(new).is_some() {
        tui.status = Some("That name is taken.".into());
        return;
    }

    for f in t.flats.iter_mut().filter(|f| f.name == old) {
        new.clone_into(&mut f.name);
    }

    for o in &mut t.opens {
        if o.floor == old {
            new.clone_into(&mut o.floor);
        }

        if o.ceil.as_deref() == Some(old) {
            o.ceil = Some(new.to_owned());
        }
    }

    tui.status = None;
    state.commit();
}

/// The buttons that add a wall, the extra wall and a floor or ceiling.
fn add_buttons(ui: &mut egui::Ui, state: &mut State, tui: &mut ThemesUi, ti: usize, theme: &Theme) {
    let free = WALL_POOL.chars().find(|&c| char_is_free(theme, c).is_ok());
    let Some(t) = state.project.themes.get_mut(ti) else {
        return;
    };
    let Some(first) = t.walls.first().map(|w| w.tex.clone()) else {
        return;
    };

    let mut added = None;
    if let Some(ch) = free.filter(|_| t.walls.len() < 4)
        && ui.button("+ wall").clicked()
    {
        t.walls.push(Wall {
            ch,
            tex: first.clone(),
        });
        added = Some(Slot::Wall(t.walls.len() - 1));
    }

    if let Some(ch) = free.filter(|_| t.extra.is_none())
        && ui
            .button("+ extra wall")
            .on_hover_text("One more wall type, for example a lever")
            .clicked()
    {
        t.extra = Some(Wall { ch, tex: first });
        added = Some(Slot::Extra);
    }

    if t.flats.len() < 5
        && let Some(tex) = t.flats.first().map(|f| f.tex.clone())
        && ui.button("+ floor / ceiling").clicked()
    {
        let name = dungeon_core::model::free_id("flat", t.flats.iter().map(|f| f.name.as_str()));
        t.flats.push(Flat { name, tex });
        added = Some(Slot::Flat(t.flats.len() - 1));
    }

    if let Some(slot) = added {
        tui.slot = slot;
        state.commit();
    }
}
