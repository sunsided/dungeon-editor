//! The Palettes tab: 16 colours per palette, the east and west wall shading, the HUD
//! palette, and a preview of a level in the palette.

use dungeon_core::model::{Facing, Level, Palette, Pixels, Project, Theme, free_id, scale_channel};
use dungeon_core::render::{Camera, Frame, Scene, VIEW_H, VIEW_W, billboards_for_level, render};
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::textures::Textures;
use crate::widgets::{id_combo, id_edit};

/// The interface state of the Palettes tab.
#[derive(Default)]
pub struct PalettesUi {
    /// The palette id being edited, applied when the field loses focus.
    id_edit: Option<String>,
    /// The slot whose colour the colour editor shows.
    slot: usize,
    /// The preview frame, reused between frames.
    frame: Frame,
    /// The preview pixels, reused between frames.
    rgba: Vec<u8>,
    /// The preview texture.
    view: Option<egui::TextureHandle>,
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, pui: &mut PalettesUi) {
    if state.project.palettes.is_empty() {
        ui.label("This game has no palettes.");
        return;
    }

    let pi = selected(state);
    egui::Panel::left("palettes_list")
        .resizable(true)
        .default_size(260.0)
        .show(ui, |ui| list(ui, state, pui, pi));
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let pi = selected(state);
            header(ui, state, pui, pi);
            ui.separator();
            slots(ui, state, pui, pi);
            ui.separator();
            preview(ui, state, tex, pui, pi);
        });
    });
}

/// The index of the selected palette: the one named by the selection, else the first.
fn selected(state: &State) -> usize {
    let p = &state.project;
    state
        .sel
        .id
        .as_deref()
        .and_then(|id| p.palettes.iter().position(|x| x.id == id))
        .unwrap_or(0)
}

/// The palette list with copy and delete, and the HUD palette.
fn list(ui: &mut egui::Ui, state: &mut State, pui: &mut PalettesUi, pi: usize) {
    ui.heading("Palettes");
    let mut pick = None;
    for (i, pal) in state.project.palettes.iter().enumerate() {
        ui.horizontal(|ui| {
            strip(ui, pal, state.project.limits.color_max());
            let users = state.project.palette_users(&pal.id).join(", ");
            let label = format!(
                "{}\n{}",
                pal.id,
                if users.is_empty() { "unused" } else { &users }
            );
            if ui.selectable_label(i == pi, label).clicked() {
                pick = Some(pal.id.clone());
            }
        });
    }

    if let Some(id) = pick {
        state.sel.id = Some(id);
        pui.id_edit = None;
    }

    list_buttons(ui, state, pi);
    ui.label(
        egui::RichText::new(format!(
            "{}/{}",
            state.project.palettes.len(),
            state.project.limits.palettes
        ))
        .weak(),
    );
    ui.separator();
    ui.strong("HUD palette");
    let ids: Vec<String> = state
        .project
        .palettes
        .iter()
        .map(|p| p.id.clone())
        .collect();
    if id_combo(ui, "hud_palette", &mut state.project.hud_palette, &ids) {
        state.commit();
    }

    ui.label(
        egui::RichText::new("The text, boxes and minimap use this palette on every screen.").weak(),
    );
}

/// The copy and delete buttons of the list.
fn list_buttons(ui: &mut egui::Ui, state: &mut State, pi: usize) {
    let p = &state.project;
    let room = p.palettes.len() < usize::from(p.limits.palettes);
    let Some(pal) = p.palettes.get(pi).cloned() else {
        return;
    };

    let users = p.palette_users(&pal.id);
    let can_delete = p.palettes.len() > 1 && users.is_empty();
    let tip = if users.is_empty() {
        "Delete this palette".to_owned()
    } else {
        format!("Used by {}", users.join(", "))
    };
    let (copy, delete) = ui
        .horizontal(|ui| {
            let copy = ui.add_enabled(room, egui::Button::new("Copy")).clicked();
            let delete = ui
                .add_enabled(can_delete, egui::Button::new("Delete"))
                .on_disabled_hover_text(tip)
                .clicked();
            (copy, delete)
        })
        .inner;

    let p = &mut state.project;
    if copy {
        let id = free_id(&pal.id, p.palettes.iter().map(|x| x.id.as_str()));
        p.palettes.push(Palette {
            id: id.clone(),
            ..pal
        });
        state.sel.id = Some(id);
        state.commit();
    } else if delete {
        p.palettes.remove(pi);
        state.sel.id = p.palettes.get(pi.saturating_sub(1)).map(|x| x.id.clone());
        state.commit();
    }
}

/// The id field and the shading buttons.
fn header(ui: &mut egui::Ui, state: &mut State, pui: &mut PalettesUi, pi: usize) {
    let Some(current) = state.project.palettes.get(pi).map(|p| p.id.clone()) else {
        return;
    };

    if let Some(new) = id_edit(ui, &mut pui.id_edit, &current)
        && state.project.palette(&new).is_none()
    {
        state.project.rename_palette(&current, &new);
        state.sel.id = Some(new);
        state.commit();
    }

    let users = state.project.palette_users(&current);
    ui.label(
        egui::RichText::new(format!(
            "Used by {}",
            if users.is_empty() {
                "nothing yet".to_owned()
            } else {
                users.join(", ")
            }
        ))
        .weak(),
    );
    ui.horizontal(|ui| {
        if ui.button("Shading: pick darker slots").clicked()
            && let Some(p) = state.project.palettes.get_mut(pi)
        {
            p.shade = p.auto_shade();
            state.commit();
        }

        if ui.button("Shading: default").clicked()
            && let Some(p) = state.project.palettes.get_mut(pi)
        {
            p.shade = default_shade();
            state.commit();
        }
    });
    ui.label(egui::RichText::new("Walls facing east or west draw each slot as its shade.").weak());
}

/// The shading of the first palette of the built-in sample.
fn default_shade() -> Vec<u8> {
    State::new()
        .project
        .palettes
        .first()
        .map_or_else(|| (0..16).collect(), |p| p.shade.clone())
}

/// What the engine uses a slot for, for the slot labels.
fn role(p: &Project, slot: u8) -> Vec<&'static str> {
    let mut out = Vec::new();
    if p.font.fg == slot {
        out.push("text");
    }

    if p.font.shadow == Some(slot) {
        out.push("text shadow");
    }

    match slot {
        3 => out.push("hit flash"),
        4 => out.push("logo shadow, arrow"),
        15 => out.push("logo"),
        _ => {}
    }

    out
}

/// The 16 slots: colour, role and shade, and the colour editor of the chosen slot.
fn slots(ui: &mut egui::Ui, state: &mut State, pui: &mut PalettesUi, pi: usize) {
    let max = state.project.limits.color_max();
    let Some(pal) = state.project.palettes.get(pi).cloned() else {
        return;
    };

    let mut changed = false;
    egui::Grid::new("palette_slots")
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            for i in 0..pal.colors.len() {
                let slot = u8::try_from(i).unwrap_or(0);
                ui.vertical(|ui| {
                    let (rect, r) =
                        ui.allocate_exact_size(egui::vec2(56.0, 32.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, 3.0, color(&pal, slot, max));
                    if pui.slot == i {
                        ui.painter().rect_stroke(
                            rect,
                            3.0,
                            egui::Stroke::new(2.0, egui::Color32::WHITE),
                            egui::StrokeKind::Outside,
                        );
                    }

                    if r.on_hover_text("Click to change the colour").clicked() {
                        pui.slot = i;
                    }

                    let roles = role(&state.project, slot).join(", ");
                    ui.label(if roles.is_empty() {
                        format!("{i}")
                    } else {
                        format!("{i} · {roles}")
                    });
                    changed |= shade_combo(ui, &mut state.project, pi, slot, max);
                });
                if (i + 1) % 8 == 0 {
                    ui.end_row();
                }
            }
        });

    ui.separator();
    changed |= color_editor(ui, &mut state.project, pi, pui.slot, max);
    if changed {
        state.touch();
    }
}

/// The shade choice of one slot. Returns whether it changed.
fn shade_combo(ui: &mut egui::Ui, p: &mut Project, pi: usize, slot: u8, max: u8) -> bool {
    let Some(pal) = p.palettes.get_mut(pi) else {
        return false;
    };

    let before = pal.shaded(slot);
    let mut v = before;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("shade").weak());
        egui::ComboBox::from_id_salt(("shade", slot))
            .width(40.0)
            .selected_text(v.to_string())
            .show_ui(ui, |ui| {
                for j in 0..16u8 {
                    ui.selectable_value(&mut v, j, j.to_string());
                }
            });
        let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 2.0, color(pal, v, max));
    });

    if v == before {
        return false;
    }

    if let Some(s) = pal.shade.get_mut(usize::from(slot)) {
        *s = v;
    }

    true
}

/// Channel sliders for the colour of `slot`, and the grid of all colours at 3 bits or less.
fn color_editor(ui: &mut egui::Ui, p: &mut Project, pi: usize, slot: usize, max: u8) -> bool {
    let Some(c) = p
        .palettes
        .get_mut(pi)
        .and_then(|pal| pal.colors.get_mut(slot))
    else {
        return false;
    };

    let before = *c;
    ui.strong(format!("Slot {slot}"));
    for (k, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
        if let Some(v) = c.get_mut(k) {
            ui.add(egui::Slider::new(v, 0..=max).text(name));
        }
    }

    if max <= 7 {
        all_colors(ui, c, max);
    }

    *c != before
}

/// A grid of every colour the channel depth allows; a click picks one.
fn all_colors(ui: &mut egui::Ui, c: &mut [u8; 3], max: u8) {
    egui::Grid::new("all_colors")
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            for r in 0..=max {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    for g in 0..=max {
                        ui.horizontal(|ui| {
                            for b in 0..=max {
                                let [rr, gg, bb] = [r, g, b].map(|v| scale_channel(v, max));
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(9.0, 9.0),
                                    egui::Sense::click(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    0.0,
                                    egui::Color32::from_rgb(rr, gg, bb),
                                );
                                if resp.clicked() {
                                    *c = [r, g, b];
                                }
                            }
                        });
                    }
                });
                if (r + 1) % 4 == 0 {
                    ui.end_row();
                }
            }
        });
}

/// The colour of `slot` for egui.
fn color(pal: &Palette, slot: u8, max: u8) -> egui::Color32 {
    let [r, g, b] = pal.rgb8(slot, max);
    egui::Color32::from_rgb(r, g, b)
}

/// The 16 colours of a palette in a row.
fn strip(ui: &mut egui::Ui, pal: &Palette, max: u8) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 12.0), egui::Sense::hover());
    for (i, slot) in (0..16u8).enumerate() {
        let x = rect.left() + 4.0 * f32::from(u8::try_from(i).unwrap_or(0));
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(4.0, 12.0));
        ui.painter().rect_filled(r, 0.0, color(pal, slot, max));
    }
}

/// A view of the first level that uses the palette, drawn in it, and the first wall of
/// that level's texture set plain and shaded.
fn preview(ui: &mut egui::Ui, state: &State, tex: &mut Textures, pui: &mut PalettesUi, pi: usize) {
    let p = &state.project;
    let Some(pal) = p.palettes.get(pi) else {
        return;
    };
    let Some(level) = p
        .levels
        .iter()
        .find(|l| l.palette == pal.id)
        .or_else(|| p.levels.first())
    else {
        return;
    };
    let Some(theme) = p.theme(&level.theme) else {
        return;
    };

    let view = render_view(ui.ctx(), p, level, theme, pal, pui);
    ui.strong(format!("Preview: {}", level.id));
    ui.horizontal(|ui| {
        ui.add(egui::Image::new(&view).fit_to_exact_size(egui::vec2(256.0, 192.0)));
        if let Some(wall) = theme.walls.first() {
            wall_thumbs(ui, tex, pal, &theme.id, &wall.tex, p.limits.color_max());
        }
    });
}

/// Render `level` in `pal` from the game start, or from cell (1, 1), into the preview
/// texture.
fn render_view(
    ctx: &egui::Context,
    p: &Project,
    level: &Level,
    theme: &Theme,
    pal: &Palette,
    pui: &mut PalettesUi,
) -> egui::TextureHandle {
    let camera = if p.start.level == level.id {
        Camera::at(p.start.x, p.start.y, p.start.face)
    } else {
        Camera::at(1, 1, Facing::S)
    };
    let scene = Scene {
        map: &level.map,
        theme,
        palette: pal,
    };
    render(
        &scene,
        camera,
        &billboards_for_level(p, level),
        &mut pui.frame,
    );
    pui.rgba.resize(VIEW_W * VIEW_H * 4, 0);
    pui.frame.to_rgba(pal, p.limits.color_max(), &mut pui.rgba);
    let image = egui::ColorImage::from_rgba_unmultiplied([VIEW_W, VIEW_H], &pui.rgba);
    match &mut pui.view {
        Some(t) => {
            t.set(image, egui::TextureOptions::NEAREST);
            t.clone()
        }
        None => pui
            .view
            .insert(ctx.load_texture("palette-view", image, egui::TextureOptions::NEAREST))
            .clone(),
    }
}

/// A wall texture in `pal`, plain and as east and west walls show it.
fn wall_thumbs(
    ui: &mut egui::Ui,
    tex: &mut Textures,
    pal: &Palette,
    theme: &str,
    wall: &Pixels,
    max: u8,
) {
    let size = egui::vec2(96.0, 96.0);
    let plain = tex.get(
        ui.ctx(),
        &format!("pal:{}:{theme}:wall", pal.id),
        wall,
        pal,
        max,
    );
    ui.add(egui::Image::new(&plain).fit_to_exact_size(size));
    let colors = (0..16)
        .map(|s| {
            pal.colors
                .get(usize::from(pal.shaded(s)))
                .copied()
                .unwrap_or_default()
        })
        .collect();
    let shaded = Palette {
        colors,
        ..pal.clone()
    };
    let dark = tex.get(
        ui.ctx(),
        &format!("pal:{}:{theme}:shaded", pal.id),
        wall,
        &shaded,
        max,
    );
    ui.add(egui::Image::new(&dark).fit_to_exact_size(size))
        .on_hover_text("The same wall, shaded (east/west)");
}
