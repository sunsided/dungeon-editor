//! The map painter: tools, brushes and the map canvas with its overlays.

use dungeon_core::model::{
    Cell, CellKind, Facing, Level, Palette, Placed, Project, Scenery, Theme,
};
use dungeon_core::reach::{Grid, arrivals};
use game_toolkit::prelude::egui;

use super::{LevelsUi, Tool, describe, level_and_theme};
use crate::state::State;
use crate::textures::Textures;
use crate::widgets::drag_u8;

/// Draw the toolbar and the map canvas.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, lui: &mut LevelsUi) {
    toolbar(ui, state, lui);
    brush_bar(ui, state, tex, lui);
    ui.separator();

    egui::ScrollArea::both().show(ui, |ui| canvas(ui, state, tex, lui));
}

/// The tool buttons, the zoom and the overlay switches.
fn toolbar(ui: &mut egui::Ui, state: &mut State, lui: &mut LevelsUi) {
    ui.horizontal_wrapped(|ui| {
        for t in Tool::ALL {
            ui.selectable_value(&mut lui.tool, t, t.label());
        }

        ui.separator();
        ui.add(egui::Slider::new(&mut lui.cell_px, 10.0..=40.0).text("zoom"));
        ui.checkbox(&mut lui.show_reach, "reachability");
        ui.checkbox(&mut lui.show_path, "path to selection");
    });

    match lui.tool {
        Tool::Object => object_picker(ui, state, lui),
        Tool::Scenery => scenery_picker(ui, state, lui),
        _ => {}
    }
}

/// The kind and count of the object tool.
fn object_picker(ui: &mut egui::Ui, state: &State, lui: &mut LevelsUi) {
    let p = &state.project;
    let kinds: Vec<&str> = p
        .monsters
        .iter()
        .map(|m| m.id.as_str())
        .chain(p.props.iter().map(|x| x.id.as_str()))
        .chain(p.npcs.iter().map(|x| x.id.as_str()))
        .collect();
    if lui.object_kind.is_empty() {
        lui.object_kind = kinds.first().map(|k| (*k).to_owned()).unwrap_or_default();
    }

    ui.horizontal(|ui| {
        ui.label("Place");
        egui::ComboBox::from_id_salt("obj_kind")
            .selected_text(lui.object_kind.as_str())
            .show_ui(ui, |ui| {
                for k in &kinds {
                    ui.selectable_value(&mut lui.object_kind, (*k).to_owned(), *k);
                }
            });
        ui.label("count");
        drag_u8(ui, &mut lui.object_count, 0..=255);
    });
}

/// The kind of the scenery tool.
fn scenery_picker(ui: &mut egui::Ui, state: &State, lui: &mut LevelsUi) {
    let kinds: Vec<&str> = state.project.decor.iter().map(|d| d.id.as_str()).collect();
    if lui.scenery_kind.is_empty() {
        lui.scenery_kind = kinds.first().map(|k| (*k).to_owned()).unwrap_or_default();
    }

    ui.horizontal(|ui| {
        ui.label("Place");
        egui::ComboBox::from_id_salt("dec_kind")
            .selected_text(lui.scenery_kind.as_str())
            .show_ui(ui, |ui| {
                for k in &kinds {
                    ui.selectable_value(&mut lui.scenery_kind, (*k).to_owned(), *k);
                }
            });
    });
}

/// The brushes of the level's texture set, with their textures.
fn brush_bar(ui: &mut egui::Ui, state: &State, tex: &mut Textures, lui: &mut LevelsUi) {
    let Some((level, theme)) = level_and_theme(&state.project, state.sel.level) else {
        ui.colored_label(egui::Color32::RED, "This level's texture set is unknown.");
        return;
    };
    let Some(pal) = state.project.palette(&level.palette) else {
        return;
    };
    let max = state.project.limits.color_max();

    ui.horizontal_wrapped(|ui| {
        ui.label("Brush:");
        for ch in theme.chars() {
            let Some(texture) = cell_texture(ui.ctx(), tex, theme, pal, max, ch) else {
                continue;
            };
            let img = egui::Image::new(&texture).fit_to_exact_size(egui::vec2(24.0, 24.0));
            let selected = lui.brush == ch && lui.tool == Tool::Paint;
            let r = ui
                .add(egui::Button::image(img).selected(selected))
                .on_hover_text(describe(theme, ch));
            if r.clicked() {
                lui.brush = ch;
                lui.tool = Tool::Paint;
            }
        }
    });
}

/// The texture that shows the map character `ch` of `theme`: the wall texture for solid
/// cells, the floor texture for open cells.
fn cell_texture(
    ctx: &egui::Context,
    tex: &mut Textures,
    theme: &Theme,
    pal: &Palette,
    max: u8,
    ch: char,
) -> Option<egui::TextureHandle> {
    let kind = theme.cell_kind(ch);
    let pixels = match kind {
        CellKind::Open(o) => &theme.flat(&o.floor)?.tex,
        other => theme.wall_texture(other)?,
    };
    let key = format!("cell:{}:{}:{ch}", theme.id, pal.id);

    Some(tex.get(ctx, &key, pixels, pal, max))
}

/// The sprite texture of an object kind.
fn kind_texture(
    ctx: &egui::Context,
    tex: &mut Textures,
    p: &Project,
    pal: &Palette,
    kind: &str,
) -> Option<egui::TextureHandle> {
    let k = p.kind(kind)?;
    let key = format!("kind:{kind}:{}", pal.id);
    Some(tex.get(ctx, &key, k.sprite(), pal, p.limits.color_max()))
}

/// The on-screen rectangle of a map cell.
fn cell_rect(origin: egui::Pos2, px: f32, cell: Cell) -> egui::Rect {
    let min = origin + egui::vec2(f32::from(cell.x) * px, f32::from(cell.y) * px);
    egui::Rect::from_min_size(min, egui::vec2(px, px))
}

/// Draw the map canvas and handle tool input.
fn canvas(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, lui: &mut LevelsUi) {
    let p = &state.project;
    let Some((level, _)) = level_and_theme(p, state.sel.level) else {
        return;
    };
    let size = egui::vec2(
        lui.cell_px * f32::from(map_width(level)),
        lui.cell_px * f32::from(u8::try_from(level.map.len()).unwrap_or(u8::MAX)),
    );
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
    let origin = resp.rect.min;

    paint_cells(
        &painter,
        ui.ctx(),
        tex,
        p,
        state.sel.level,
        origin,
        lui.cell_px,
    );
    paint_overlays(&painter, state, lui, origin);

    let hovered = resp
        .hover_pos()
        .and_then(|pos| pos_to_cell(origin, lui.cell_px, pos, level));
    if let Some(cell) = hovered {
        let text = describe_cell(p, state.sel.level, cell);
        resp.clone().on_hover_text_at_pointer(text);
    }

    handle_input(&resp, state, lui, hovered);
}

/// The width of a level map in cells.
fn map_width(level: &Level) -> u8 {
    u8::try_from(level.map.iter().map(String::len).max().unwrap_or(0)).unwrap_or(u8::MAX)
}

/// The map cell under a screen position, if any.
fn pos_to_cell(origin: egui::Pos2, px: f32, pos: egui::Pos2, level: &Level) -> Option<Cell> {
    let rel = (pos - origin) / px;
    if rel.x < 0.0 || rel.y < 0.0 {
        return None;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "rel is non-negative here, and values above 255 saturate and fail the map check below"
    )]
    let cell = Cell::new(rel.x as u8, rel.y as u8);

    level.cell(cell).map(|_| cell)
}

/// The tooltip of a map cell: position, character, object, scenery and event.
fn describe_cell(p: &Project, li: usize, cell: Cell) -> String {
    let Some((level, theme)) = level_and_theme(p, li) else {
        return String::new();
    };
    let ch = level.cell(cell).unwrap_or(' ');
    let lines = [
        Some(format!("{},{}: {}", cell.x, cell.y, describe(theme, ch))),
        level
            .object_at(cell)
            .map(|o| format!("object {} ×{}", o.kind, o.count)),
        level.decor_at(cell).map(|d| format!("scenery {}", d.kind)),
        level
            .event_at(cell)
            .map(|e| format!("event: {} action(s)", e.actions.len())),
    ];

    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

/// Paint every cell: its texture, scenery, object and event marker.
fn paint_cells(
    painter: &egui::Painter,
    ctx: &egui::Context,
    tex: &mut Textures,
    p: &Project,
    li: usize,
    origin: egui::Pos2,
    px: f32,
) {
    let Some((level, theme)) = level_and_theme(p, li) else {
        return;
    };
    let Some(pal) = p.palette(&level.palette) else {
        return;
    };
    let max = p.limits.color_max();
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));

    for cell in level.cells() {
        let rect = cell_rect(origin, px, cell);
        let ch = level.cell(cell).unwrap_or(' ');
        match cell_texture(ctx, tex, theme, pal, max, ch) {
            Some(t) => painter.image(t.id(), rect, uv, egui::Color32::WHITE),
            None => painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(255, 0, 255)),
        };

        paint_cell_letter(painter, rect, theme, ch);
    }

    for d in &level.decor {
        if let Some(t) = kind_texture(ctx, tex, p, pal, &d.kind) {
            painter.image(
                t.id(),
                cell_rect(origin, px, d.cell()).shrink(px * 0.1),
                uv,
                egui::Color32::WHITE,
            );
        }
    }

    for o in &level.objects {
        paint_object(
            painter,
            ctx,
            tex,
            p,
            pal,
            o,
            cell_rect(origin, px, o.cell()),
        );
    }

    for e in &level.events {
        let r = cell_rect(origin, px, e.at);
        painter.circle_filled(
            r.right_top() + egui::vec2(-px * 0.2, px * 0.2),
            px * 0.15,
            egui::Color32::YELLOW,
        );
    }
}

/// Mark doors, locked doors, stairs and secret walls with their letter.
fn paint_cell_letter(painter: &egui::Painter, rect: egui::Rect, theme: &Theme, ch: char) {
    let mark = match theme.cell_kind(ch) {
        CellKind::Door => "D",
        CellKind::Locked => "L",
        CellKind::Stairs => "S",
        CellKind::Secret => "X",
        _ => return,
    };
    let font = egui::FontId::monospace(rect.height() * 0.6);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        mark,
        font,
        egui::Color32::from_rgb(255, 230, 120),
    );
}

/// Paint an object sprite with its count.
fn paint_object(
    painter: &egui::Painter,
    ctx: &egui::Context,
    tex: &mut Textures,
    p: &Project,
    pal: &Palette,
    o: &Placed,
    rect: egui::Rect,
) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    match kind_texture(ctx, tex, p, pal, &o.kind) {
        Some(t) => painter.image(t.id(), rect, uv, egui::Color32::WHITE),
        None => painter.rect_filled(rect.shrink(rect.width() * 0.3), 2.0, egui::Color32::RED),
    };

    if o.count > 1 {
        let font = egui::FontId::proportional(rect.height() * 0.45);
        painter.text(
            rect.left_bottom(),
            egui::Align2::LEFT_BOTTOM,
            o.count.to_string(),
            font,
            egui::Color32::WHITE,
        );
    }
}

/// Paint the reachability, path, start, preview camera and selection overlays.
fn paint_overlays(painter: &egui::Painter, state: &State, lui: &LevelsUi, origin: egui::Pos2) {
    let p = &state.project;
    let li = state.sel.level;
    let px = lui.cell_px;
    let Some(level) = p.levels.get(li) else {
        return;
    };

    if lui.show_reach || lui.show_path {
        reach_overlay(painter, state, lui, origin);
    }

    if p.start.level == level.id {
        arrow(
            painter,
            cell_rect(origin, px, p.start.cell()),
            p.start.face,
            egui::Color32::GREEN,
        );
    }

    if let Some((cell, face)) = lui.preview.position(li) {
        arrow(
            painter,
            cell_rect(origin, px, cell),
            face,
            egui::Color32::from_rgb(80, 220, 255),
        );
    }

    if let Some(cell) = state.sel.cell {
        painter.rect_stroke(
            cell_rect(origin, px, cell),
            0.0,
            egui::Stroke::new(2.0, egui::Color32::WHITE),
            egui::StrokeKind::Inside,
        );
    }
}

/// Tint unreachable cells, ring the arrivals, and draw the path to the selection.
fn reach_overlay(painter: &egui::Painter, state: &State, lui: &LevelsUi, origin: egui::Pos2) {
    let p = &state.project;
    let li = state.sel.level;
    let px = lui.cell_px;
    let Some(grid) = p.levels.get(li).and_then(|l| Grid::for_level(p, l)) else {
        return;
    };
    let starts = arrivals(p, li);
    let reach = grid.reach(starts.iter().copied());

    if lui.show_reach {
        let lost = egui::Color32::from_rgba_unmultiplied(255, 0, 0, 90);
        for cell in grid.passable_cells().filter(|&c| !reach.is_reachable(c)) {
            painter.rect_filled(cell_rect(origin, px, cell), 0.0, lost);
        }

        for &a in &starts {
            painter.circle_stroke(
                cell_rect(origin, px, a).center(),
                px * 0.4,
                egui::Stroke::new(2.0, egui::Color32::GREEN),
            );
        }
    }

    if lui.show_path
        && let Some(path) = state.sel.cell.and_then(|c| reach.path_to(c))
    {
        let pts: Vec<egui::Pos2> = path
            .iter()
            .map(|&c| cell_rect(origin, px, c).center())
            .collect();
        painter.add(egui::Shape::line(
            pts,
            egui::Stroke::new(3.0, egui::Color32::from_rgb(255, 200, 0)),
        ));
    }
}

/// An arrow in `rect` that points to `face`.
fn arrow(painter: &egui::Painter, rect: egui::Rect, face: Facing, color: egui::Color32) {
    let (dx, dy) = face.delta();
    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "dx and dy are -1, 0 or 1"
    )]
    let dir = egui::vec2(dx as f32, dy as f32) * rect.width() * 0.35;
    painter.arrow(
        rect.center() - dir,
        dir * 2.0,
        egui::Stroke::new(2.5, color),
    );
}

/// Apply the active tool to the hovered cell on click or drag.
fn handle_input(
    resp: &egui::Response,
    state: &mut State,
    lui: &mut LevelsUi,
    hovered: Option<Cell>,
) {
    let Some(cell) = hovered else {
        return;
    };

    if resp.secondary_clicked() {
        state.sel.cell = Some(cell);
        return;
    }

    let painting = lui.tool == Tool::Paint
        && (resp.dragged() || resp.drag_started())
        && resp.ctx.input(|i| i.pointer.primary_down());
    if !(resp.clicked() || painting) {
        return;
    }

    let li = state.sel.level;
    let p = &mut state.project;
    let Some(level) = p.levels.get_mut(li) else {
        return;
    };

    match lui.tool {
        Tool::Select => state.sel.cell = Some(cell),
        Tool::Paint => {
            level.set_cell(cell, lui.brush);
        }
        Tool::Object => place_object(level, cell, &lui.object_kind, lui.object_count),
        Tool::Scenery => place_scenery(level, cell, &lui.scenery_kind),
        Tool::Erase => {
            level.objects.retain(|o| o.cell() != cell);
            level.decor.retain(|d| d.cell() != cell);
            level.events.retain(|e| e.at != cell);
        }
        Tool::Start => {
            p.start.level = level.id.clone();
            p.start.x = cell.x;
            p.start.y = cell.y;
        }
    }

    if lui.tool != Tool::Paint {
        state.sel.cell = Some(cell);
        state.commit();
    }
}

/// Put an object of `kind` on `cell`, in place of the object there.
fn place_object(level: &mut Level, cell: Cell, kind: &str, count: u8) {
    if kind.is_empty() {
        return;
    }

    level.objects.retain(|o| o.cell() != cell);
    level.objects.push(Placed {
        kind: kind.to_owned(),
        x: cell.x,
        y: cell.y,
        count,
    });
}

/// Put scenery of `kind` on `cell`, in place of the scenery there.
fn place_scenery(level: &mut Level, cell: Cell, kind: &str) {
    if kind.is_empty() {
        return;
    }

    level.decor.retain(|d| d.cell() != cell);
    level.decor.push(Scenery {
        kind: kind.to_owned(),
        x: cell.x,
        y: cell.y,
    });
}
