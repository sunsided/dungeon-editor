//! The Font & HUD tab: the glyphs and colours of the font, the font sheet, the HUD tiles
//! and a preview of text in a box.

use dungeon_core::model::{Font, Palette, Pixels};
use dungeon_core::paint;
use dungeon_core::render::sheet::{self, SHEET_COLS};
use game_toolkit::prelude::egui;

use crate::state::{State, sample};
use crate::textures::{Textures, upload};
use crate::widgets::pixel::{Edit, PixelUi, PreviewKind, Target, png};

/// The size of one glyph pixel in the glyph editor, in points.
const CELL: f32 = 30.0;

/// The scale of the font sheet and the text preview.
const SHEET_SCALE: f32 = 3.0;

/// The size of a HUD tile button, in points.
const TILE_BUTTON: f32 = 40.0;

/// The size of a glyph: 7 by 7 pixels.
const GLYPH: usize = 7;

/// The names of the 8 frame pieces, in the order of the HUD frame.
const FRAME_NAMES: [&str; 8] = [
    "top-left",
    "top",
    "top-right",
    "left",
    "right",
    "bottom-left",
    "bottom",
    "bottom-right",
];

/// The 3 by 3 layout of the HUD tile buttons: frame pieces around the background.
const TILE_GRID: [[HudTile; 3]; 3] = [
    [HudTile::Frame(0), HudTile::Frame(1), HudTile::Frame(2)],
    [HudTile::Frame(3), HudTile::Bg, HudTile::Frame(4)],
    [HudTile::Frame(5), HudTile::Frame(6), HudTile::Frame(7)],
];

/// A HUD tile that the tile editor can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HudTile {
    /// The background tile.
    Bg,
    /// The frame piece with this index, 0 to 7.
    Frame(usize),
    /// The battle arrow.
    Arrow,
}

impl HudTile {
    /// The name of the tile for the user.
    fn name(self) -> String {
        match self {
            Self::Bg => "background tile".into(),
            Self::Frame(i) => format!("frame {}", FRAME_NAMES.get(i).unwrap_or(&"piece")),
            Self::Arrow => "battle arrow".into(),
        }
    }

    /// The key of the tile's texture and its PNG file name.
    fn key(self) -> String {
        match self {
            Self::Bg => "hud_bg".into(),
            Self::Frame(i) => format!("hud_frame_{i}"),
            Self::Arrow => "hud_arrow".into(),
        }
    }
}

/// The interface state of the Font & HUD tab.
pub struct FontUi {
    /// The glyph in the glyph editor.
    glyph: char,
    /// The HUD tile in the tile editor, if one is selected.
    tile: Option<HudTile>,
    /// The pixel editor of the HUD tiles.
    pixel: PixelUi,
    /// The text of the preview.
    sample: String,
    /// The value that the glyph stroke in progress paints: `None` when no stroke runs.
    stroke: Option<u8>,
    /// The result of the last sheet import or export.
    status: Option<String>,
    /// The font sheet texture.
    sheet: Option<egui::TextureHandle>,
    /// The preview texture.
    preview: Option<egui::TextureHandle>,
}

impl Default for FontUi {
    fn default() -> Self {
        Self {
            glyph: 'A',
            tile: None,
            pixel: PixelUi::default(),
            sample: "THE QUICK BROWN FOX JUMPS|OVER 0123456789 LAZY DOGS!".into(),
            stroke: None,
            status: None,
            sheet: None,
            preview: None,
        }
    }
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, tex: &mut Textures, fui: &mut FontUi) {
    let p = &state.project;
    let Some(pal) = p
        .palette(&p.hud_palette)
        .or_else(|| p.palettes.first())
        .cloned()
    else {
        ui.label("This game has no palettes.");
        return;
    };

    egui::Panel::left("font_left")
        .resizable(true)
        .default_size(480.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                font_card(ui, state, fui);
                ui.separator();
                preview(ui, state, fui);
            });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            glyph_editor(ui, state, fui, &pal);
            ui.separator();
            hud_tiles(ui, state, tex, fui, &pal);
        });
    });
}

/// The font sheet to pick a glyph, the colours and the sheet buttons.
fn font_card(ui: &mut egui::Ui, state: &mut State, fui: &mut FontUi) {
    ui.heading("Font");
    let (w, h, rgba) = sheet::font_sheet(&state.project);
    let t = upload(&mut fui.sheet, ui.ctx(), "font-sheet", [w, h], &rgba);
    let size = t.resolution_vec2() * SHEET_SCALE;
    let r = ui.add(
        egui::Image::new(&t)
            .fit_to_exact_size(size)
            .sense(egui::Sense::click()),
    );
    let cell = 8.0 * SHEET_SCALE;
    if let Some(pos) = r.interact_pointer_pos().filter(|_| r.clicked()) {
        let rel = (pos - r.rect.min) / cell;
        if let Some(ch) = sheet_char(rel.x, rel.y) {
            fui.glyph = ch;
        }
    }

    if let Some(i) = Font::CHARS.chars().position(|c| c == fui.glyph) {
        let at = egui::vec2(cell_pos(i % SHEET_COLS), cell_pos(i / SHEET_COLS)) * cell;
        let rect = egui::Rect::from_min_size(r.rect.min + at, egui::vec2(cell, cell));
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, egui::Color32::ORANGE),
            egui::StrokeKind::Inside,
        );
    }

    colours(ui, state);
    sheet_buttons(ui, state, fui);
    ui.weak("Colours are slots of the HUD palette (Palettes tab). Click a glyph to edit it.");
}

/// The position of sheet cell `i` in cells, as a float.
fn cell_pos(i: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "a sheet has fewer than 100 cells a side: exact in f32"
    )]
    let v = i as f32;
    v
}

/// The character of the sheet cell at `(x, y)` in cells, if the cell has a glyph.
fn sheet_char(x: f32, y: f32) -> Option<char> {
    if !(x >= 0.0 && y >= 0.0 && x < 64.0 && y < 64.0) {
        return None;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "0 <= x, y < 64, checked above"
    )]
    let (col, row) = (x as usize, y as usize);
    if col >= SHEET_COLS {
        return None;
    }

    Font::CHARS
        .chars()
        .nth(row * SHEET_COLS + col)
        .filter(|&c| c != ' ')
}

/// The text, shadow and background slots of the font.
fn colours(ui: &mut egui::Ui, state: &mut State) {
    let font = &mut state.project.font;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Text");
        changed |= slot_combo(ui, "font_fg", &mut font.fg);
        ui.label("Shadow");
        let mut shadow = font.shadow;
        egui::ComboBox::from_id_salt("font_shadow")
            .selected_text(shadow.map_or("none".into(), |s| format!("slot {s}")))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut shadow, None, "none");
                for s in 0..16 {
                    ui.selectable_value(&mut shadow, Some(s), format!("slot {s}"));
                }
            });
        if shadow != font.shadow {
            font.shadow = shadow;
            changed = true;
        }

        ui.label("Background");
        changed |= slot_combo(ui, "font_bg", &mut font.bg);
    });
    if changed {
        state.commit();
    }
}

/// A combo box of the 16 palette slots. Returns whether the value changed.
fn slot_combo(ui: &mut egui::Ui, id: &str, v: &mut u8) -> bool {
    let before = *v;
    egui::ComboBox::from_id_salt(id)
        .selected_text(format!("slot {v}"))
        .show_ui(ui, |ui| {
            for s in 0..16 {
                ui.selectable_value(v, s, format!("slot {s}"));
            }
        });
    *v != before
}

/// Import and export the sheet, and the default font.
fn sheet_buttons(ui: &mut egui::Ui, state: &mut State, fui: &mut FontUi) {
    ui.horizontal(|ui| {
        if ui
            .button("Import sheet...")
            .on_hover_text("A PNG with 16 characters per row in 8 by 8 cells, in the order shown")
            .clicked()
        {
            fui.status = import_sheet(state).err();
        }

        if ui.button("Export sheet...").clicked() {
            let (w, h, rgba) = sheet::font_sheet(&state.project);
            fui.status = png::export_rgba(&rgba, w, h, "font").err();
        }

        if ui.button("Default font").clicked() {
            state.project.font = sample().font;
            state.commit();
        }
    });
    if let Some(s) = &fui.status {
        ui.colored_label(ui.visuals().warn_fg_color, s);
    }
}

/// Ask for a sheet and replace the glyphs with the glyphs in it.
///
/// # Errors
///
/// Returns a message for the user when the file cannot be read or is no sheet.
fn import_sheet(state: &mut State) -> Result<(), String> {
    let Some((w, h, rgba)) = png::import_rgba()? else {
        return Ok(());
    };

    let glyphs = sheet::glyphs_from_sheet(&rgba, w, h).map_err(|e| e.to_string())?;
    for (ch, g) in glyphs {
        if let Some(old) = state.project.font.glyphs.get_mut(&ch) {
            *old = g;
        }
    }

    state.commit();
    Ok(())
}

/// The preview: the text in a box, drawn with the font and the HUD tiles.
fn preview(ui: &mut egui::Ui, state: &State, fui: &mut FontUi) {
    ui.heading("Preview");
    let (w, h, rgba) = sheet::text_box(&state.project, &fui.sample, 3);
    let t = upload(&mut fui.preview, ui.ctx(), "font-preview", [w, h], &rgba);
    ui.add(egui::Image::new(&t).fit_to_exact_size(t.resolution_vec2() * 2.0));
    ui.add(egui::TextEdit::singleline(&mut fui.sample).desired_width(f32::INFINITY));
}

/// The glyph editor: click or drag to draw, the move buttons, clear and default.
fn glyph_editor(ui: &mut egui::Ui, state: &mut State, fui: &mut FontUi, pal: &Palette) {
    let ch = fui.glyph;
    ui.horizontal(|ui| {
        ui.heading(format!("Glyph '{ch}'"));
        let moves = [
            ("Left", -1, 0),
            ("Right", 1, 0),
            ("Up", 0, -1),
            ("Down", 0, 1),
        ];
        for (label, dx, dy) in moves {
            if ui
                .small_button(label)
                .on_hover_text("Move the glyph")
                .clicked()
            {
                paint::shift(glyph_mut(state, ch), dx, dy, 0);
                state.commit();
            }
        }

        if ui.small_button("Clear").clicked() {
            *glyph_mut(state, ch) = Pixels::filled(GLYPH, GLYPH, 0);
            state.commit();
        }

        if ui.small_button("Default").clicked() {
            if let Some(g) = sample().font.glyphs.remove(&ch) {
                *glyph_mut(state, ch) = g;
            }

            state.commit();
        }
    });

    glyph_canvas(ui, state, fui, pal);
    ui.weak(
        "Click or drag to draw. The orange box is the original 5 by 7 area; glyphs can use 7 by 7.",
    );
}

/// The glyph of `ch`, made empty if the font has none.
fn glyph_mut(state: &mut State, ch: char) -> &mut Pixels {
    state
        .project
        .font
        .glyphs
        .entry(ch)
        .or_insert_with(|| Pixels::filled(GLYPH, GLYPH, 0))
}

/// The 7 by 7 drawing grid of the glyph.
fn glyph_canvas(ui: &mut egui::Ui, state: &mut State, fui: &mut FontUi, pal: &Palette) {
    let max = state.project.limits.color_max();
    let side = CELL * 7.0;
    let (r, painter) = ui.allocate_painter(egui::vec2(side, side), egui::Sense::click_and_drag());
    let at = |x: usize, y: usize| r.rect.min + egui::vec2(cell_pos(x), cell_pos(y)) * CELL;

    if r.is_pointer_button_down_on()
        && let Some(pos) = r.interact_pointer_pos()
    {
        let rel = (pos - r.rect.min) / CELL;
        if let (Some(x), Some(y)) = (grid_index(rel.x), grid_index(rel.y)) {
            let g = glyph_mut(state, fui.glyph);
            let v = *fui.stroke.get_or_insert(u8::from(g.get(x, y) == Some(0)));
            if g.get(x, y) != Some(v) {
                g.set(x, y, v);
                state.touch();
            }
        }
    } else {
        fui.stroke = None;
    }

    let rgb = |slot: u8| {
        let [red, green, blue] = pal.rgb8(slot, max);
        egui::Color32::from_rgb(red, green, blue)
    };
    let bg = state.project.hud.bg.get(0, 0).unwrap_or(0);
    painter.rect_filled(r.rect, 0.0, rgb(bg));
    let fg = rgb(state.project.font.fg);
    let g = state.project.font.glyphs.get(&fui.glyph);
    for y in 0..GLYPH {
        for x in 0..GLYPH {
            if g.and_then(|g| g.get(x, y)).is_some_and(|v| v != 0) {
                let cell = egui::Rect::from_min_size(at(x, y), egui::vec2(CELL, CELL));
                painter.rect_filled(cell.shrink(1.0), 0.0, fg);
            }
        }
    }

    let grid = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30));
    for i in 1..GLYPH {
        painter.vline(at(i, 0).x, r.rect.y_range(), grid);
        painter.hline(r.rect.x_range(), at(0, i).y, grid);
    }

    let original = egui::Rect::from_min_size(r.rect.min, egui::vec2(CELL * 5.0, side));
    let orange = egui::Stroke::new(
        1.0,
        egui::Color32::from_rgba_unmultiplied(224, 168, 79, 128),
    );
    painter.rect_stroke(original, 0.0, orange, egui::StrokeKind::Inside);
}

/// The glyph pixel index of a grid position in cells, if it is inside the grid.
fn grid_index(v: f32) -> Option<usize> {
    if !(0.0..7.0).contains(&v) {
        return None;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "0 <= v < 7, checked above"
    )]
    let i = v as usize;
    Some(i)
}

/// The HUD tile buttons and the editor of the selected tile.
fn hud_tiles(
    ui: &mut egui::Ui,
    state: &mut State,
    tex: &mut Textures,
    fui: &mut FontUi,
    pal: &Palette,
) {
    ui.heading("HUD tiles");
    let max = state.project.limits.color_max();
    ui.horizontal_top(|ui| {
        egui::Grid::new("hud_tiles").spacing([2.0, 2.0]).show(ui, |ui| {
            for row in TILE_GRID {
                for t in row {
                    tile_button(ui, state, tex, fui, pal, t);
                }

                ui.end_row();
            }
        });
        ui.vertical(|ui| {
            tile_button(ui, state, tex, fui, pal, HudTile::Arrow);
            ui.weak("The background tile fills every empty part of the screen and sits behind each letter. The 8 frame pieces draw every box. Click one to edit it.");
        });
    });

    let Some(t) = fui.tile else {
        return;
    };

    ui.separator();
    ui.strong(format!("Editing: {}", t.name()));
    tile_actions(ui, state, t);
    let name = t.key();
    let Some(pixels) = tile_mut(state, t) else {
        return;
    };
    let target = Target {
        pixels,
        palette: pal,
        max,
        transparent: t == HudTile::Arrow,
        preview: PreviewKind::Tile,
        name: &name,
    };
    match fui.pixel.show(ui, target) {
        Edit::None => {}
        Edit::Live => state.touch(),
        Edit::Done => state.commit(),
    }
}

/// One HUD tile button: a picture of the tile that selects it.
fn tile_button(
    ui: &mut egui::Ui,
    state: &State,
    tex: &mut Textures,
    fui: &mut FontUi,
    pal: &Palette,
    t: HudTile,
) {
    let max = state.project.limits.color_max();
    let hud = &state.project.hud;
    let px = match t {
        HudTile::Bg => Some(&hud.bg),
        HudTile::Frame(i) => hud.frame.get(i),
        HudTile::Arrow => Some(&hud.arrow),
    };
    let Some(px) = px else {
        return;
    };

    let handle = tex.get(ui.ctx(), &t.key(), px, pal, max);
    let image = egui::Image::new(&handle).fit_to_exact_size(egui::vec2(TILE_BUTTON, TILE_BUTTON));
    let r = ui.add(egui::Button::image(image).selected(fui.tile == Some(t)));
    if r.on_hover_text(t.name()).clicked() {
        fui.tile = Some(t);
    }
}

/// The Default and Mirror buttons of the tile editor.
fn tile_actions(ui: &mut egui::Ui, state: &mut State, t: HudTile) {
    ui.horizontal(|ui| {
        if ui.small_button("Default").clicked() {
            let base = sample().hud;
            let px = match t {
                HudTile::Bg => Some(base.bg),
                HudTile::Frame(i) => base.frame.get(i).cloned(),
                HudTile::Arrow => Some(base.arrow),
            };
            if let (Some(px), Some(slot)) = (px, tile_mut(state, t)) {
                *slot = px;
                state.commit();
            }
        }

        if let HudTile::Frame(i) = t
            && ui
                .small_button("Mirror to the other pieces")
                .on_hover_text("Make the other corners or edges from this one")
                .clicked()
        {
            paint::mirror_frame(&mut state.project.hud, i);
            state.commit();
        }
    });
}

/// The pixels of HUD tile `t`, if the HUD has it.
fn tile_mut(state: &mut State, t: HudTile) -> Option<&mut Pixels> {
    let hud = &mut state.project.hud;
    match t {
        HudTile::Bg => Some(&mut hud.bg),
        HudTile::Frame(i) => hud.frame.get_mut(i),
        HudTile::Arrow => Some(&mut hud.arrow),
    }
}
