//! The Texture sets tab: walls, doors, stairs, the extra wall, floors and ceilings, the sky
//! and the open cell types of each set, with the pixel editor.

mod opens;
mod slots;

use dungeon_core::model::{Flat, OpenCell, Palette, Pixels, Project, Theme, Wall, free_id};
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::textures::Textures;
use crate::widgets::id_edit;
use crate::widgets::pixel::{Edit, PixelUi, PreviewKind, Target};

pub use slots::Slot;

/// The map characters that new walls take, in this order (from the original editor).
const WALL_POOL: &str = "#MWHKTPOCABEFGIJNQRUVYZ";

/// The interface state of the Texture sets tab.
#[derive(Default)]
pub struct ThemesUi {
    /// The texture set id being edited, applied when the field loses focus.
    id_edit: Option<String>,
    /// The texture that the pixel editor shows.
    slot: Slot,
    /// A floor or ceiling name being edited: the flat index and the text.
    flat_edit: Option<(usize, String)>,
    /// The pixel editor.
    pixel: PixelUi,
    /// The last refused change, for the user.
    status: Option<String>,
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, tui: &mut ThemesUi) {
    if state.project.themes.is_empty() {
        ui.label("This game has no texture sets.");
        return;
    }

    egui::Panel::left("themes_list")
        .resizable(true)
        .default_size(240.0)
        .show(ui, |ui| list(ui, state, tex, tui));
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let ti = selected(state);
            header(ui, state, tui, ti);
            if let Some(s) = &tui.status {
                ui.colored_label(egui::Color32::LIGHT_RED, s);
            }

            ui.separator();
            slots::show(ui, state, tex, tui, ti);
            ui.separator();
            editor(ui, state, tui, ti);
            ui.separator();
            opens::show(ui, state, tui, ti);
        });
    });
}

/// The index of the selected texture set: the one named by the selection, else the first.
fn selected(state: &State) -> usize {
    let p = &state.project;
    state
        .sel
        .id
        .as_deref()
        .and_then(|id| p.themes.iter().position(|t| t.id == id))
        .unwrap_or(0)
}

/// The palette that shows the textures of the set `id`: the palette of the first level that
/// uses it, else the first palette.
fn palette_for(p: &Project, id: &str) -> Option<Palette> {
    p.levels
        .iter()
        .find(|l| l.theme == id)
        .and_then(|l| p.palette(&l.palette))
        .or_else(|| p.palettes.first())
        .cloned()
}

/// The list of texture sets with copy, blank and delete.
fn list(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, tui: &mut ThemesUi) {
    ui.heading("Texture sets");
    let ti = selected(state);
    let max = state.project.limits.color_max();
    let mut pick = None;
    for (i, t) in state.project.themes.iter().enumerate() {
        ui.horizontal(|ui| {
            if let (Some(w), Some(pal)) = (t.walls.first(), palette_for(&state.project, &t.id)) {
                let h = tex.get(
                    ui.ctx(),
                    &format!("theme:{}:{}:w0", t.id, pal.id),
                    &w.tex,
                    &pal,
                    max,
                );
                ui.add(egui::Image::new(&h).fit_to_exact_size(egui::vec2(28.0, 28.0)));
            }

            let users = state.project.theme_users(&t.id).join(", ");
            let label = format!(
                "{}\n{}",
                t.id,
                if users.is_empty() { "unused" } else { &users }
            );
            if ui.selectable_label(i == ti, label).clicked() {
                pick = Some(t.id.clone());
            }
        });
    }

    if let Some(id) = pick {
        state.sel.id = Some(id);
        tui.id_edit = None;
        tui.flat_edit = None;
    }

    list_buttons(ui, state, ti);
}

/// The copy, blank and delete buttons of the list.
fn list_buttons(ui: &mut egui::Ui, state: &mut State, ti: usize) {
    let p = &state.project;
    let room = p.themes.len() < usize::from(p.limits.themes);
    let Some(t) = p.themes.get(ti).cloned() else {
        return;
    };

    let users = p.theme_users(&t.id);
    let can_delete = p.themes.len() > 1 && users.is_empty();
    let tip = if users.is_empty() {
        "Delete this set".to_owned()
    } else {
        format!("Used by {}", users.join(", "))
    };
    let (copy, blank_set, delete) = ui
        .horizontal(|ui| {
            let copy = ui.add_enabled(room, egui::Button::new("Copy")).clicked();
            let blank_set = ui
                .add_enabled(room, egui::Button::new("Blank"))
                .on_hover_text("A new set with plain textures")
                .clicked();
            let delete = ui
                .add_enabled(can_delete, egui::Button::new("Delete"))
                .on_disabled_hover_text(tip)
                .clicked();
            (copy, blank_set, delete)
        })
        .inner;

    let p = &mut state.project;
    let taken = || p.themes.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let added = if copy {
        let id = free_id(&t.id, taken().iter().map(String::as_str));
        Some(Theme { id, ..t })
    } else if blank_set {
        Some(blank(p, free_id("SET", taken().iter().map(String::as_str))))
    } else {
        None
    };

    if let Some(new) = added {
        state.sel.id = Some(new.id.clone());
        p.themes.push(new);
        state.commit();
    } else if delete {
        p.themes.remove(ti);
        state.sel.id = p.themes.get(ti.saturating_sub(1)).map(|x| x.id.clone());
        state.commit();
    }
}

/// A texture set with plain textures of the sizes of the project limits.
fn blank(p: &Project, id: String) -> Theme {
    let l = &p.limits;
    let (w, f) = (usize::from(l.wall_tex), usize::from(l.flat_tex));
    let flat = |name: &str, v| Flat {
        name: name.into(),
        tex: Pixels::filled(f, f, v),
    };

    Theme {
        id,
        walls: vec![Wall {
            ch: '#',
            tex: Pixels::filled(w, w, 2),
        }],
        door: Pixels::filled(w, w, 5),
        locked: Pixels::filled(w, w, 6),
        stairs: Pixels::filled(w, w, 1),
        extra: None,
        flats: vec![flat("floor", 14), flat("ceiling", 1)],
        opens: vec![
            OpenCell {
                ch: '.',
                floor: "floor".into(),
                ceil: Some("ceiling".into()),
            },
            OpenCell {
                ch: ',',
                floor: "floor".into(),
                ceil: None,
            },
        ],
        sky: Pixels::filled(usize::from(l.sky_w), usize::from(l.sky_h), 12),
        open_as: '.',
    }
}

/// The id field of the selected set.
fn header(ui: &mut egui::Ui, state: &mut State, tui: &mut ThemesUi, ti: usize) {
    let Some(current) = state.project.themes.get(ti).map(|t| t.id.clone()) else {
        return;
    };

    if let Some(new) = id_edit(ui, &mut tui.id_edit, &current)
        && state.project.theme(&new).is_none()
    {
        state.project.rename_theme(&current, &new);
        state.sel.id = Some(new);
        state.commit();
    }
}

/// The pixel editor for the selected texture.
fn editor(ui: &mut egui::Ui, state: &mut State, tui: &mut ThemesUi, ti: usize) {
    let p = &mut state.project;
    let max = p.limits.color_max();
    let Some(id) = p.themes.get(ti).map(|t| t.id.clone()) else {
        return;
    };
    let Some(palette) = palette_for(p, &id) else {
        ui.label("The game has no palette to show the textures.");
        return;
    };
    let Some(theme) = p.themes.get_mut(ti) else {
        return;
    };

    let slot = tui.slot;
    let label = slot.label(theme);
    let preview = match slot {
        Slot::Sky => PreviewKind::Sky,
        Slot::Flat(_) => PreviewKind::Tile,
        _ => PreviewKind::Wall,
    };
    let Some(pixels) = slot.pixels_mut(theme) else {
        tui.slot = Slot::default();
        return;
    };

    ui.strong(format!("Editing: {label}"));
    let name = format!("{id}_{label}").replace(' ', "_");
    let target = Target {
        pixels,
        palette: &palette,
        max,
        transparent: false,
        preview,
        name: &name,
    };
    match tui.pixel.show(ui, target) {
        Edit::None => {}
        Edit::Live => state.touch(),
        Edit::Done => state.commit(),
    }
}

/// Whether `ch` can be a new map character in `theme`: one printable ASCII character that
/// the set does not use yet and that is not a fixed character.
fn char_is_free(theme: &Theme, ch: char) -> Result<(), String> {
    if !ch.is_ascii_graphic() {
        return Err("A map character must be one printable ASCII character.".into());
    }

    if theme.chars().contains(&ch) {
        return Err(format!("'{ch}' is already used in this texture set."));
    }

    Ok(())
}

/// A one-character field for the map character `ch` of `theme`. Returns the new character
/// when the user typed a valid one; a refusal goes to `status`.
fn char_field(
    ui: &mut egui::Ui,
    theme: &Theme,
    ch: char,
    salt: impl std::hash::Hash + std::fmt::Debug,
    status: &mut Option<String>,
) -> Option<char> {
    let mut text = ch.to_string();
    let r = ui
        .add(
            egui::TextEdit::singleline(&mut text)
                .id_salt(salt)
                .desired_width(22.0)
                .font(egui::TextStyle::Monospace),
        )
        .on_hover_text("map character");
    if !r.changed() {
        return None;
    }

    let new = text.chars().find(|&c| c != ch)?;
    if new == ch {
        return None;
    }

    match char_is_free(theme, new) {
        Ok(()) => {
            *status = None;
            Some(new)
        }
        Err(e) => {
            *status = Some(e);
            None
        }
    }
}

/// Change the map character `old` of the set `ti` to `new`, on every map that uses the set.
/// `set` stores the new character in the set.
fn rechar(state: &mut State, ti: usize, old: char, new: char, set: impl FnOnce(&mut Theme)) {
    let Some(id) = state.project.themes.get(ti).map(|t| t.id.clone()) else {
        return;
    };

    state.project.replace_char(&id, old, new);
    if let Some(t) = state.project.themes.get_mut(ti) {
        set(t);
    }

    state.commit();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed, used, non-ASCII and space characters are refused.
    #[test]
    fn map_chars_are_checked() {
        let state = State::new();
        let t = &state.project.themes[0];
        for bad in ['D', 'L', 'S', 'X', ' ', 'é', t.walls[0].ch, t.open_as] {
            assert!(char_is_free(t, bad).is_err(), "{bad:?}");
        }

        let free = WALL_POOL.chars().find(|&c| char_is_free(t, c).is_ok());
        assert!(free.is_some());
    }

    /// The wall pool has a free character for every wall up to the fourth.
    #[test]
    fn walls_up_to_four_get_free_chars() {
        let mut t = State::new().project.themes[0].clone();
        t.walls.truncate(1);
        while t.walls.len() < 4 {
            let ch = WALL_POOL
                .chars()
                .find(|&c| char_is_free(&t, c).is_ok())
                .expect("the pool has a free character");
            let tex = t.walls[0].tex.clone();
            t.walls.push(Wall { ch, tex });
        }

        assert_eq!(t.walls.len(), 4);
    }

    /// A blank set has textures of the limit sizes and validates.
    #[test]
    fn blank_set_validates() {
        let mut state = State::new();
        let t = blank(&state.project, "NEW".into());
        assert_eq!(
            t.walls[0].tex.width(),
            usize::from(state.project.limits.wall_tex)
        );
        state.project.themes.push(t);
        let problems: Vec<_> = dungeon_core::validate::validate(&state.project)
            .into_iter()
            .filter(|d| d.loc.id.as_deref() == Some("NEW"))
            .collect();
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
