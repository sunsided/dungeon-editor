//! The font as a PNG sheet, and text in a framed box, drawn with the HUD tiles.
//!
//! A sheet has [`SHEET_COLS`] characters per row in 8 by 8 cells, in the order of
//! [`Font::CHARS`]. The space has a cell but no glyph.

use std::collections::BTreeMap;

use crate::game::{Tile, TileMap};
use crate::model::{Font, Pixels, Project};
use crate::screens::SCREEN_W;
use crate::validate::wrap;

use super::screen::tiles_rgba;

/// The characters per sheet row.
pub const SHEET_COLS: usize = 16;

/// The size of a glyph in pixels: 7 by 7.
const GLYPH: usize = 7;

/// The least difference in luminance between ink and background, 0 to 255.
const INK_CONTRAST: u32 = 40;

/// An RGBA image: width and height in pixels, then 4 bytes per pixel, row by row.
pub type Rgba = (usize, usize, Vec<u8>);

/// Why a sheet cannot be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SheetError {
    /// The image is smaller than one sheet.
    #[error("the sheet must be at least {w} by {h} pixels")]
    TooSmall {
        /// The least width.
        w: usize,
        /// The least height.
        h: usize,
    },
    /// The pixel bytes do not match the size.
    #[error("the image data does not match its size")]
    BadData,
}

/// The number of sheet rows.
fn sheet_rows() -> usize {
    Font::CHARS.chars().count().div_ceil(SHEET_COLS)
}

/// The font of `p` as a sheet, in the HUD palette, on the background tile.
#[must_use]
pub fn font_sheet(p: &Project) -> Rgba {
    let mut map = TileMap::default();
    for (i, ch) in Font::CHARS.chars().enumerate() {
        let tile = if ch == ' ' { Tile::Bg } else { Tile::Glyph(ch) };
        map.put(i % SHEET_COLS, i / SHEET_COLS, tile);
    }

    let rows = sheet_rows();
    (
        SHEET_COLS * 8,
        rows * 8,
        tiles_rgba(p, &map, SHEET_COLS, rows),
    )
}

/// `text` in a framed box the width of the screen, with `lines` text lines: the text wraps
/// and is cut to fit. A `|` starts a new line.
#[must_use]
pub fn text_box(p: &Project, text: &str, lines: usize) -> Rgba {
    let mut map = TileMap::default();
    let last = lines + 1;
    let right = SCREEN_W - 1;
    for x in 0..SCREEN_W {
        let (top, bottom) = match x {
            0 => (0, 5),
            x if x == right => (2, 7),
            _ => (1, 6),
        };
        map.put(x, 0, Tile::Frame(top));
        map.put(x, last, Tile::Frame(bottom));
    }

    let wrapped = wrap(&text.to_uppercase(), SCREEN_W - 2);
    for y in 1..last {
        map.put(0, y, Tile::Frame(3));
        map.put(right, y, Tile::Frame(4));
        let line = wrapped.get(y - 1).map_or("", String::as_str);
        for (x, ch) in line.chars().take(SCREEN_W - 2).enumerate() {
            map.put(x + 1, y, if ch == ' ' { Tile::Bg } else { Tile::Glyph(ch) });
        }
    }

    let rows = last + 1;
    (SCREEN_W * 8, rows * 8, tiles_rgba(p, &map, SCREEN_W, rows))
}

/// Read the glyphs from a sheet image of `w` by `h` pixels. A glyph starts one pixel from
/// the left of its cell, as in the game and in the sheets of the original editor. A sheet scaled up by a whole
/// factor reads too. The most common luminance is the background; pixels much brighter
/// (on a dark background) or much darker (on a light one) are ink.
///
/// # Errors
///
/// Returns [`SheetError`] when the data does not match the size, or the image is smaller
/// than one sheet.
pub fn glyphs_from_sheet(
    rgba: &[u8],
    w: usize,
    h: usize,
) -> Result<BTreeMap<char, Pixels>, SheetError> {
    if w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(rgba.len()) {
        return Err(SheetError::BadData);
    }

    let (need_w, need_h) = (SHEET_COLS * 8, sheet_rows() * 8);
    let k = ((w + need_w / 2) / need_w).max(1);
    if w < need_w * k || h < need_h * k {
        return Err(SheetError::TooSmall {
            w: need_w,
            h: need_h,
        });
    }

    let lum = |x: usize, y: usize| -> u32 {
        let i = ((y * k) * w + x * k) * 4;
        rgba.get(i..i + 3).map_or(0, |c| {
            (30 * u32::from(c[0]) + 59 * u32::from(c[1]) + 11 * u32::from(c[2])) / 100
        })
    };
    let bg = background(need_w, need_h, &lum);
    let ink = |x, y| {
        let l = lum(x, y);
        if bg < 128 {
            l > bg + INK_CONTRAST
        } else {
            l + INK_CONTRAST < bg
        }
    };

    let mut glyphs = BTreeMap::new();
    for (i, ch) in Font::CHARS.chars().enumerate().filter(|&(_, c)| c != ' ') {
        let (cx, cy) = ((i % SHEET_COLS) * 8, (i / SHEET_COLS) * 8);
        let rows = (0..GLYPH)
            .map(|y| {
                (0..GLYPH)
                    .map(|x| if ink(cx + x + 1, cy + y) { '1' } else { '0' })
                    .collect()
            })
            .collect();
        glyphs.insert(ch, Pixels(rows));
    }

    Ok(glyphs)
}

/// The most common luminance of a `w` by `h` area, in steps of 16.
fn background(w: usize, h: usize, lum: &impl Fn(usize, usize) -> u32) -> u32 {
    let mut hist = [0usize; 17];
    for y in 0..h {
        for x in 0..w {
            let bucket = usize::try_from((lum(x, y) + 8) / 16).unwrap_or(16).min(16);
            if let Some(n) = hist.get_mut(bucket) {
                *n += 1;
            }
        }
    }

    let top = (0..hist.len())
        .max_by_key(|&i| hist.get(i).copied().unwrap_or(0))
        .unwrap_or(0);
    u32::try_from(top).unwrap_or(0) * 16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::import_upstream_json;

    /// The upstream sample game.
    const SAMPLE: &str = include_str!("../../../../tests/fixtures/default.json");

    /// The sample font survives an export and an import, also at twice the size.
    #[test]
    fn sheet_round_trips() {
        let p = import_upstream_json(SAMPLE).expect("the sample imports");
        let (w, h, rgba) = font_sheet(&p);
        let back = glyphs_from_sheet(&rgba, w, h).expect("the sheet reads");
        for (ch, g) in &back {
            assert_eq!(Some(g), p.font.glyphs.get(ch), "glyph {ch}");
        }

        let big: Vec<u8> = (0..h * 2)
            .flat_map(|y| (0..w * 2).map(move |x| ((y / 2) * w + x / 2) * 4))
            .flat_map(|i| rgba[i..i + 4].to_vec())
            .collect();
        assert_eq!(glyphs_from_sheet(&big, w * 2, h * 2), Ok(back));
        assert!(matches!(
            glyphs_from_sheet(&rgba[..4 * 8], 8, 1),
            Err(SheetError::TooSmall { .. })
        ));
        assert_eq!(glyphs_from_sheet(&rgba, w, h + 1), Err(SheetError::BadData));
    }

    /// A text box has the frame around the wrapped text.
    #[test]
    fn text_box_size() {
        let p = import_upstream_json(SAMPLE).expect("the sample imports");
        let (w, h, rgba) = text_box(&p, "hello there", 3);
        assert_eq!((w, h), (256, 40));
        assert_eq!(rgba.len(), w * h * 4);
    }
}
