//! The preview next to the pixel editor: the image tiled, shaded or repeated.

use dungeon_core::model::{Palette, Pixels, TRANSPARENT};
use dungeon_core::paint;
use game_toolkit::prelude::egui;

use super::{PixelUi, Target};

/// The kind of preview for an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    /// A floor or ceiling: 3 by 3 tiles.
    Tile,
    /// A wall: 2 by 2 tiles, and 2 by 2 tiles as east and west walls show them.
    Wall,
    /// The sky: 3 times side by side.
    Sky,
    /// A sprite: at 1x and 2x, over the grey of the game's sprite preview.
    Sprite,
}

/// The background colour of the sprite preview.
const SPRITE_BG: [u8; 4] = [0x4a, 0x54, 0x66, 255];

/// The gap between the plain and the shaded wall preview, in pixels.
const GAP: usize = 4;

impl PixelUi {
    /// Draw the preview of `t`, if its kind has one.
    pub(super) fn draw_preview(&mut self, ui: &mut egui::Ui, t: &Target<'_>) {
        let (label, image, zoom) = match t.preview {
            PreviewKind::Tile => ("tiled", tiled(t.pixels, t.palette, t.max, 3, 3, false), 2.0),
            PreviewKind::Wall => (
                "tiled, then east/west shade",
                wall(t.pixels, t.palette, t.max),
                1.0,
            ),
            PreviewKind::Sky => (
                "repeated",
                tiled(t.pixels, t.palette, t.max, 3, 1, false),
                1.0,
            ),
            PreviewKind::Sprite => ("sizes", sprite(t.pixels, t.palette, t.max), 1.0),
        };

        let size = egui::vec2(to_f32(image.resolution()[0]), to_f32(image.resolution()[1])) * zoom;
        let tex = match &mut self.preview {
            Some(tex) => {
                tex.set(image, egui::TextureOptions::NEAREST);
                tex.clone()
            }
            None => self
                .preview
                .insert(ui.ctx().load_texture(
                    "pixel-preview",
                    image,
                    egui::TextureOptions::NEAREST,
                ))
                .clone(),
        };

        ui.label(egui::RichText::new(label).weak());
        ui.add(egui::Image::new(&tex).fit_to_exact_size(size));
    }
}

/// The image `nx` by `ny` times side by side, shaded as east and west walls with `shaded`.
fn tiled(
    px: &Pixels,
    palette: &Palette,
    max: u8,
    nx: usize,
    ny: usize,
    shaded: bool,
) -> egui::ColorImage {
    let (w, h) = (px.width(), px.height());
    let (tw, th) = (w * nx, h * ny);
    let mut rgba = vec![0u8; tw * th * 4];
    blit(&mut rgba, tw, (0, 0), px, palette, max, (nx, ny), shaded);

    egui::ColorImage::from_rgba_unmultiplied([tw, th], &rgba)
}

/// The wall preview: 2 by 2 plain, a gap, then 2 by 2 shaded.
fn wall(px: &Pixels, palette: &Palette, max: u8) -> egui::ColorImage {
    let (w, h) = (px.width(), px.height());
    let (tw, th) = (w * 4 + GAP, h * 2);
    let mut rgba = vec![0u8; tw * th * 4];
    blit(&mut rgba, tw, (0, 0), px, palette, max, (2, 2), false);
    blit(
        &mut rgba,
        tw,
        (w * 2 + GAP, 0),
        px,
        palette,
        max,
        (2, 2),
        true,
    );

    egui::ColorImage::from_rgba_unmultiplied([tw, th], &rgba)
}

/// The sprite at 1x and 2x side by side, over [`SPRITE_BG`].
fn sprite(px: &Pixels, palette: &Palette, max: u8) -> egui::ColorImage {
    let (w, h) = (px.width(), px.height());
    let (tw, th) = (w * 3 + 3 * GAP, h * 2);
    let mut out: Vec<u8> = std::iter::repeat_n(SPRITE_BG, tw * th).flatten().collect();
    let src = paint::to_rgba(px, palette, max);
    let mut put = |x: usize, y: usize, c: &[u8]| {
        let o = (y * tw + x) * 4;
        if c.get(3).is_some_and(|&a| a > 0)
            && let Some(dst) = out.get_mut(o..o + 4)
        {
            dst.copy_from_slice(c);
        }
    };

    for y in 0..h {
        for x in 0..w {
            let Some(c) = src.get((y * w + x) * 4..(y * w + x) * 4 + 4) else {
                continue;
            };

            put(GAP + x, h + y, c);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                put(w + 2 * GAP + 2 * x + dx, 2 * y + dy, c);
            }
        }
    }

    egui::ColorImage::from_rgba_unmultiplied([tw, th], &out)
}

/// Copy the image `n.0` by `n.1` times into `out`, a buffer `stride` pixels wide, from the
/// pixel `at`. Pixels outside `out` are skipped.
#[expect(
    clippy::too_many_arguments,
    reason = "a blit takes its target, place, source and look"
)]
fn blit(
    out: &mut [u8],
    stride: usize,
    at: (usize, usize),
    px: &Pixels,
    palette: &Palette,
    max: u8,
    n: (usize, usize),
    shaded: bool,
) {
    let src = paint::to_rgba(px, palette, max);
    let (w, h) = (px.width(), px.height());
    for ty in 0..n.1 {
        for tx in 0..n.0 {
            for y in 0..h {
                for x in 0..w {
                    let o = ((at.1 + ty * h + y) * stride + at.0 + tx * w + x) * 4;
                    let rgb = if shaded {
                        shaded_rgba(px, palette, max, x, y)
                    } else {
                        src.get((y * w + x) * 4..(y * w + x) * 4 + 4)
                            .and_then(|s| <[u8; 4]>::try_from(s).ok())
                    };
                    if let (Some(dst), Some(c)) = (out.get_mut(o..o + 4), rgb) {
                        dst.copy_from_slice(&c);
                    }
                }
            }
        }
    }
}

/// The RGBA colour of pixel `(x, y)` as east and west walls show it.
fn shaded_rgba(px: &Pixels, palette: &Palette, max: u8, x: usize, y: usize) -> Option<[u8; 4]> {
    let v = px.get(x, y)?;
    if v == TRANSPARENT {
        return Some([0, 0, 0, 0]);
    }

    let rgb = palette.rgb8(palette.shaded(v), max);
    Some([rgb[0], rgb[1], rgb[2], 255])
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
