//! Pixel art, palettes, font, HUD and title.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Cell;

/// The pixel value of a transparent pixel, as [`Pixels::get`] returns it.
pub const TRANSPARENT: u8 = 0xFF;

/// A paletted image: one string per row, one character per pixel.
///
/// The characters `0` to `9` and `a` to `f` are palette slots 0 to 15. The character `.` is a
/// transparent pixel; only sprites can have them. Font glyphs use `0` and `1` only.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Pixels(pub Vec<String>);

impl Pixels {
    /// An image of `w` by `h` pixels, all set to `fill`.
    #[must_use]
    pub fn filled(w: usize, h: usize, fill: u8) -> Self {
        let ch = Self::char_of(fill);
        Self(vec![std::iter::repeat_n(ch, w).collect(); h])
    }

    /// The width in pixels: the length of the first row.
    #[must_use]
    pub fn width(&self) -> usize {
        self.0.first().map_or(0, String::len)
    }

    /// The height in pixels.
    #[must_use]
    pub fn height(&self) -> usize {
        self.0.len()
    }

    /// The pixel at column `x` and row `y`: a slot 0 to 15, or [`TRANSPARENT`].
    ///
    /// Returns `None` outside the image or for a character that is not a pixel.
    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> Option<u8> {
        let byte = *self.0.get(y)?.as_bytes().get(x)?;
        Self::value_of(byte)
    }

    /// Set the pixel at column `x` and row `y` to `v`, a slot 0 to 15 or [`TRANSPARENT`].
    ///
    /// Returns `false` and changes nothing outside the image.
    pub fn set(&mut self, x: usize, y: usize, v: u8) -> bool {
        let Some(row) = self.0.get_mut(y) else {
            return false;
        };

        if x >= row.len() || !row.is_char_boundary(x) || !row.is_char_boundary(x + 1) {
            return false;
        }

        let mut buf = [0u8; 4];
        row.replace_range(x..=x, Self::char_of(v).encode_utf8(&mut buf));
        true
    }

    /// Whether the image is `w` by `h` pixels and all characters are pixels.
    ///
    /// `transparent` allows the `.` character.
    #[must_use]
    pub fn is_well_formed(&self, w: usize, h: usize, transparent: bool) -> bool {
        self.height() == h
            && self.0.iter().all(|row| {
                row.len() == w
                    && row
                        .bytes()
                        .all(|b| Self::value_of(b).is_some_and(|v| transparent || v != TRANSPARENT))
            })
    }

    /// The pixel value of a row character, or `None` for a character that is not a pixel.
    #[must_use]
    pub fn value_of(byte: u8) -> Option<u8> {
        match byte {
            b'.' => Some(TRANSPARENT),
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }

    /// The row character of a pixel value. Values above 15 become `.`.
    #[must_use]
    pub fn char_of(v: u8) -> char {
        char::from_digit(u32::from(v), 16).unwrap_or('.')
    }
}

/// A palette of 16 colours, with a shading map for east and west walls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palette {
    /// The palette id.
    pub id: String,
    /// The 16 colours as red, green and blue. Each channel is 0 to [`super::Limits::color_max`].
    pub colors: Vec<[u8; 3]>,
    /// For each of the 16 slots, the slot that east and west walls show in its place.
    pub shade: Vec<u8>,
}

impl Palette {
    /// The colour of `slot` as 8-bit RGB, scaled from `max` per channel.
    ///
    /// A missing slot is black.
    #[must_use]
    pub fn rgb8(&self, slot: u8, max: u8) -> [u8; 3] {
        let Some(c) = self.colors.get(usize::from(slot)) else {
            return [0, 0, 0];
        };

        c.map(|v| scale_channel(v, max))
    }

    /// A shading map that gives each slot a darker slot of a similar hue.
    ///
    /// A port of the original editor's `autoShade`: the target is the colour at 55 %
    /// brightness. Only slots with a lower luminance are candidates, and a difference in
    /// hue counts twice. A slot without a darker candidate keeps itself.
    #[must_use]
    pub fn auto_shade(&self) -> Vec<u8> {
        let lum =
            |c: [u8; 3]| 0.3 * f64::from(c[0]) + 0.59 * f64::from(c[1]) + 0.11 * f64::from(c[2]);
        let colors: Vec<[f64; 3]> = self.colors.iter().map(|c| c.map(f64::from)).collect();

        self.colors
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let want = c.map(|v| f64::from(v) * 0.55);
                let mw = want.iter().sum::<f64>() / 3.0;
                let dist = |d: &[f64; 3]| {
                    let md = d.iter().sum::<f64>() / 3.0;
                    (0..3)
                        .map(|k| {
                            (d[k] - want[k]).powi(2) + 2.0 * ((d[k] - md) - (want[k] - mw)).powi(2)
                        })
                        .sum::<f64>()
                };
                let best = self
                    .colors
                    .iter()
                    .zip(&colors)
                    .enumerate()
                    .filter(|&(j, (&d, _))| lum(d) < lum(c) || (c == [0, 0, 0] && j == i))
                    .min_by(|a, b| dist(a.1.1).total_cmp(&dist(b.1.1)))
                    .map_or(i, |(j, _)| j);
                u8::try_from(best).unwrap_or(0)
            })
            .collect()
    }

    /// The brightest slot, by the sum of its channels: the colour of a hit flash.
    #[must_use]
    pub fn brightest(&self) -> u8 {
        (0..self.colors.len())
            .filter_map(|i| u8::try_from(i).ok())
            .max_by_key(|&i| {
                self.colors
                    .get(usize::from(i))
                    .map_or(0, |c| c.iter().map(|&v| u32::from(v)).sum::<u32>())
            })
            .unwrap_or(0)
    }

    /// The slot that east and west walls show in place of `slot`.
    #[must_use]
    pub fn shaded(&self, slot: u8) -> u8 {
        self.shade.get(usize::from(slot)).copied().unwrap_or(slot)
    }
}

/// Scale a channel value of 0 to `max` to 0 to 255, rounded to the nearest value.
#[must_use]
pub fn scale_channel(v: u8, max: u8) -> u8 {
    if max == 0 {
        return 0;
    }

    let scaled = (u32::from(v.min(max)) * 255 + u32::from(max) / 2) / u32::from(max);
    u8::try_from(scaled).unwrap_or(u8::MAX)
}

/// The text font: a 7 by 7 glyph per character, and its colours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Font {
    /// The glyph of each character: 7 rows of 7 characters `0` or `1`.
    pub glyphs: BTreeMap<char, Pixels>,
    /// The palette slot of the text.
    pub fg: u8,
    /// The palette slot of the text shadow, or `None` for no shadow.
    pub shadow: Option<u8>,
    /// The palette slot of the text background, kept from the original project. The game
    /// draws the HUD background tile behind text instead.
    pub bg: u8,
}

impl Font {
    /// The characters that the font must have. A space needs no glyph.
    pub const CHARS: &'static str = " !'+,-./0123456789:>?ABCDEFGHIJKLMNOPQRSTUVWXYZ";

    /// Whether `ch` is in [`Font::CHARS`] or is the line break `|`.
    #[must_use]
    pub fn can_show(ch: char) -> bool {
        ch == '|' || Self::CHARS.contains(ch)
    }
}

/// The HUD tiles. All tiles are 8 by 8 palette pixels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hud {
    /// The background tile of panels.
    pub bg: Pixels,
    /// The 8 frame tiles: corners and edges.
    pub frame: Vec<Pixels>,
    /// The battle arrow that points at the selected enemy.
    pub arrow: Pixels,
}

/// The fixed texts of the game. A `|` in a text starts a new line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Texts {
    /// The text after the title screen.
    pub intro: String,
    /// The three pages of the ending.
    pub ending: Vec<String>,
    /// The one or two lines of the title logo, up to 10 characters each.
    pub logo: Vec<String>,
    /// The text after the ending, up to 10 characters.
    pub the_end: String,
}

/// How the title screen looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TitleMode {
    /// The text logo over a view that turns around [`Title::at`].
    #[default]
    Logo,
    /// The 64 by 48 [`Title::image`] over the turning view.
    Image,
    /// The full-screen 128 by 96 [`Title::picture`].
    Picture,
}

/// The title screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Title {
    /// How the title looks.
    pub mode: TitleMode,
    /// The id of the title palette.
    pub palette: String,
    /// The cell on the start level that the view turns around.
    pub at: Cell,
    /// The 64 by 48 image for [`TitleMode::Image`]. It can have transparent pixels.
    pub image: Option<Pixels>,
    /// The 128 by 96 picture for [`TitleMode::Picture`].
    pub picture: Option<Pixels>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Set and get agree, and a set outside the image fails.
    #[test]
    fn pixels_set_get() {
        let mut p = Pixels::filled(4, 2, 3);
        assert!(p.set(1, 1, 12));
        assert!(p.set(0, 0, TRANSPARENT));
        assert!(!p.set(4, 0, 1));

        assert_eq!(p.get(1, 1), Some(12));
        assert_eq!(p.get(0, 0), Some(TRANSPARENT));
        assert_eq!(p.0[1], "3c33");
        assert!(p.is_well_formed(4, 2, true));
        assert!(!p.is_well_formed(4, 2, false));
    }

    /// Automatic shading maps every slot to a slot that is not brighter.
    #[test]
    fn auto_shade_darkens() {
        let p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        let lum = |c: [u8; 3]| 3 * u32::from(c[0]) + 6 * u32::from(c[1]) + u32::from(c[2]);
        for pal in &p.palettes {
            let shade = pal.auto_shade();
            assert_eq!(shade.len(), pal.colors.len());
            for (i, &s) in shade.iter().enumerate() {
                assert!(
                    lum(pal.colors[usize::from(s)]) <= lum(pal.colors[i]),
                    "{}: slot {i}",
                    pal.id
                );
            }
        }
    }

    /// Channel scaling maps the ends of the range to 0 and 255.
    #[test]
    fn channel_scale_ends() {
        assert_eq!(scale_channel(0, 7), 0);
        assert_eq!(scale_channel(7, 7), 255);
        assert_eq!(scale_channel(9, 7), 255);
    }
}
