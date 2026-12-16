//! GPU textures of project pixel art, cached per project generation.

use std::collections::HashMap;

use dungeon_core::model::{Palette, Pixels, TRANSPARENT};
use game_toolkit::prelude::egui;

/// A cache of egui textures, keyed by a caller-chosen name.
///
/// The cache empties itself when the project generation changes, so textures never show
/// stale pixels after an edit, undo or redo.
#[derive(Default)]
pub struct Textures {
    /// The textures by key.
    map: HashMap<String, egui::TextureHandle>,
    /// The project generation that the textures belong to.
    generation: u64,
}

impl Textures {
    /// Empty the cache if `generation` differs from the one of the cached textures.
    pub fn sync(&mut self, generation: u64) {
        if generation != self.generation {
            self.map.clear();
            self.generation = generation;
        }
    }

    /// The texture of `pixels` in `palette`, made on first use.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        pixels: &Pixels,
        palette: &Palette,
        max: u8,
    ) -> egui::TextureHandle {
        if let Some(t) = self.map.get(key) {
            return t.clone();
        }

        let image = color_image(pixels, palette, max);
        let handle = ctx.load_texture(key, image, egui::TextureOptions::NEAREST);
        self.map.insert(key.to_owned(), handle.clone());
        handle
    }
}

/// Put RGBA pixels of `size` into the texture in `slot`: a new texture named `name` on
/// first use, the same texture after that. Gives the texture.
pub fn upload(
    slot: &mut Option<egui::TextureHandle>,
    ctx: &egui::Context,
    name: &str,
    size: [usize; 2],
    rgba: &[u8],
) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba);
    match slot {
        Some(t) => {
            t.set(image, egui::TextureOptions::NEAREST);
            t.clone()
        }
        None => slot
            .insert(ctx.load_texture(name, image, egui::TextureOptions::NEAREST))
            .clone(),
    }
}

/// The pixels as an egui image. Transparent pixels get alpha 0.
#[must_use]
pub fn color_image(pixels: &Pixels, palette: &Palette, max: u8) -> egui::ColorImage {
    let (width, height) = (pixels.width(), pixels.height());
    let mut rgba = Vec::with_capacity(width * height * 4);

    for row in 0..height {
        for col in 0..width {
            let slot = pixels.get(col, row).unwrap_or(0);
            if slot == TRANSPARENT {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let [red, green, blue] = palette.rgb8(slot, max);
                rgba.extend_from_slice(&[red, green, blue, 255]);
            }
        }
    }

    egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba)
}
