//! The canvas of the pixel editor: the image, the grid and the pointer tools.

use dungeon_core::model::Pixels;
use dungeon_core::paint;
use game_toolkit::prelude::egui;

use super::{Drag, Edit, PixelUi, Target, Tool};
use crate::textures::color_image;

/// The display scale for an image `w` pixels wide, as in the original editor.
fn scale_for(w: usize) -> f32 {
    match w {
        0..=16 => 16.0,
        17..=32 => 12.0,
        33..=64 => 7.0,
        _ => 5.0,
    }
}

impl PixelUi {
    /// Draw the canvas and apply the pointer tools to the pixels.
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui, t: &mut Target<'_>) -> Edit {
        let (w, h) = (t.pixels.width(), t.pixels.height());
        let scale = scale_for(w);
        let size = egui::vec2(to_f32(w), to_f32(h)) * scale;
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        self.last_canvas = Some(rect);

        let at = response
            .hover_pos()
            .or_else(|| ui.input(|i| i.pointer.interact_pos()))
            .map(|p| pixel_at(rect, scale, p));
        let edit = at.map_or(Edit::None, |at| self.pointer(ui, &response, t.pixels, at));

        let shown = self.overlay(t.pixels);
        self.paint_canvas(ui, rect, scale, shown.as_ref().unwrap_or(t.pixels), t);

        edit
    }

    /// Apply the pointer to the pixels: press, drag and release.
    fn pointer(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        px: &mut Pixels,
        at: paint::Point,
    ) -> Edit {
        let (pressed, down, alt) = ui.input(|i| {
            let p = &i.pointer;
            let pressed = if p.button_pressed(egui::PointerButton::Primary) {
                Some(self.prim)
            } else if p.button_pressed(egui::PointerButton::Secondary) {
                Some(self.sec)
            } else {
                None
            };
            let secondary = p.button_pressed(egui::PointerButton::Secondary);
            (
                pressed.map(|v| (v, secondary)),
                p.any_down(),
                i.modifiers.alt,
            )
        });

        if let Some((value, secondary)) = pressed
            && response.hovered()
        {
            return self.press(px, at, value, secondary, alt);
        }

        let Some(drag) = self.drag else {
            return Edit::None;
        };
        if down {
            return self.move_to(px, drag, at);
        }

        self.drag = None;
        if matches!(self.tool, Tool::Line | Tool::Rect) {
            self.shape(px, drag.start, at, drag.value);
        }

        Edit::Done
    }

    /// A button went down on pixel `at` with the colour `value`.
    fn press(
        &mut self,
        px: &mut Pixels,
        at: paint::Point,
        value: u8,
        secondary: bool,
        alt: bool,
    ) -> Edit {
        if self.tool == Tool::Pick || alt {
            let picked = usize::try_from(at.0)
                .ok()
                .zip(usize::try_from(at.1).ok())
                .and_then(|(x, y)| px.get(x, y));
            if let Some(v) = picked {
                if secondary {
                    self.sec = v;
                } else {
                    self.prim = v;
                }
            }

            return Edit::None;
        }

        if self.tool == Tool::Fill {
            return if paint::fill(px, at, value) {
                Edit::Done
            } else {
                Edit::None
            };
        }

        self.drag = Some(Drag {
            start: at,
            last: at,
            value,
        });
        if self.tool == Tool::Pencil {
            paint::plot(px, at, value);
            return Edit::Live;
        }

        Edit::None
    }

    /// The pointer moved to `at` with a button down.
    fn move_to(&mut self, px: &mut Pixels, drag: Drag, at: paint::Point) -> Edit {
        if self.tool == Tool::Pencil && at != drag.last {
            paint::line(px, drag.last, at, drag.value);
        }

        self.drag = Some(Drag { last: at, ..drag });
        if self.tool == Tool::Pencil {
            Edit::Live
        } else {
            Edit::None
        }
    }

    /// Draw the line or rectangle of the active tool.
    fn shape(&self, px: &mut Pixels, a: paint::Point, b: paint::Point, v: u8) {
        if self.tool == Tool::Line {
            paint::line(px, a, b, v);
        } else {
            paint::rect(px, a, b, v);
        }
    }

    /// The image with the shape of a line or rectangle drag drawn over it, if one runs.
    fn overlay(&self, px: &Pixels) -> Option<Pixels> {
        let drag = self.drag?;
        if !matches!(self.tool, Tool::Line | Tool::Rect) {
            return None;
        }

        let mut shown = px.clone();
        self.shape(&mut shown, drag.start, drag.last, drag.value);
        Some(shown)
    }

    /// Paint `shown` into `rect`, with a grid when the pixels are big enough.
    fn paint_canvas(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        scale: f32,
        shown: &Pixels,
        t: &Target<'_>,
    ) {
        let image = color_image(shown, t.palette, t.max);
        let tex = match &mut self.canvas {
            Some(tex) => {
                tex.set(image, egui::TextureOptions::NEAREST);
                tex.id()
            }
            None => self
                .canvas
                .insert(
                    ui.ctx()
                        .load_texture("pixel-canvas", image, egui::TextureOptions::NEAREST),
                )
                .id(),
        };

        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, egui::Color32::from_gray(40));
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.image(tex, rect, uv, egui::Color32::WHITE);
        if scale >= 8.0 {
            grid(&p, rect, scale, shown.width(), shown.height());
        }
    }
}

/// Grid lines between the pixels, and centre lines on a square image.
fn grid(p: &egui::Painter, rect: egui::Rect, scale: f32, w: usize, h: usize) {
    let thin = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(16));
    for x in 1..w {
        let px = rect.left() + to_f32(x) * scale;
        p.vline(px, rect.y_range(), thin);
    }

    for y in 1..h {
        let py = rect.top() + to_f32(y) * scale;
        p.hline(rect.x_range(), py, thin);
    }

    if w == h {
        let strong = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(34));
        p.vline(rect.center().x, rect.y_range(), strong);
        p.hline(rect.x_range(), rect.center().y, strong);
    }
}

/// The pixel under the screen position `pos`. It can be outside the image.
fn pixel_at(rect: egui::Rect, scale: f32, pos: egui::Pos2) -> paint::Point {
    let rel = (pos - rect.min) / scale;
    (to_i32(rel.x.floor()), to_i32(rel.y.floor()))
}

/// A pixel count as `f32`.
fn to_f32(n: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "image sizes stay below 2^24: exact in f32"
    )]
    let f = n as f32;
    f
}

/// A screen distance in pixels as `i32`, clamped to a range far outside any image.
fn to_i32(f: f32) -> i32 {
    let clamped = if f.is_finite() {
        f.clamp(-10_000.0, 10_000.0)
    } else {
        0.0
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::as_conversions,
        reason = "the value is finite and clamped to +-10000 above: it fits in i32"
    )]
    let i = clamped as i32;
    i
}
