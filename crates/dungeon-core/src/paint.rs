//! Pixel art editing: drawing tools, transforms and RGBA conversion of [`Pixels`].
//!
//! All operations clip to the image, so a coordinate outside it changes nothing.

use crate::model::{Hud, Palette, Pixels, TRANSPARENT};

/// A pixel position: column and row. Can be outside the image.
pub type Point = (i32, i32);

/// The cells of the line from `a` to `b`, both ends included (Bresenham).
#[must_use]
pub fn line_points(a: Point, b: Point) -> Vec<Point> {
    let (mut x, mut y) = a;
    let dx = (b.0 - x).abs();
    let dy = -(b.1 - y).abs();
    let sx = if x < b.0 { 1 } else { -1 };
    let sy = if y < b.1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut out = Vec::with_capacity(usize::try_from(dx.max(-dy)).unwrap_or(0) + 1);

    loop {
        out.push((x, y));
        if (x, y) == b {
            break;
        }

        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }

        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }

    out
}

/// Set the pixel at `p` to `v`, if `p` is inside the image.
pub fn plot(img: &mut Pixels, p: Point, v: u8) {
    if let (Ok(x), Ok(y)) = (usize::try_from(p.0), usize::try_from(p.1)) {
        img.set(x, y, v);
    }
}

/// Draw the line from `a` to `b` in `v`.
pub fn line(img: &mut Pixels, a: Point, b: Point, v: u8) {
    for p in line_points(a, b) {
        plot(img, p, v);
    }
}

/// Draw the outline of the rectangle with the corners `a` and `b` in `v`.
pub fn rect(img: &mut Pixels, a: Point, b: Point, v: u8) {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    line(img, (x0, y0), (x1, y0), v);
    line(img, (x0, y1), (x1, y1), v);
    line(img, (x0, y0), (x0, y1), v);
    line(img, (x1, y0), (x1, y1), v);
}

/// Flood fill the 4-connected region of the colour at `p` with `v`.
///
/// Returns whether a pixel changed. The work stack holds at most four entries per pixel.
pub fn fill(img: &mut Pixels, p: Point, v: u8) -> bool {
    let (Ok(x), Ok(y)) = (usize::try_from(p.0), usize::try_from(p.1)) else {
        return false;
    };
    let Some(from) = img.get(x, y) else {
        return false;
    };
    if from == v {
        return false;
    }

    let mut stack = vec![(x, y)];
    while let Some((x, y)) = stack.pop() {
        if img.get(x, y) != Some(from) {
            continue;
        }

        img.set(x, y, v);
        stack.push((x + 1, y));
        stack.push((x, y + 1));
        if let Some(l) = x.checked_sub(1) {
            stack.push((l, y));
        }

        if let Some(u) = y.checked_sub(1) {
            stack.push((x, u));
        }
    }

    true
}

/// Mirror the image left to right.
pub fn mirror(img: &mut Pixels) {
    for row in &mut img.0 {
        *row = row.chars().rev().collect();
    }
}

/// Flip the image upside down.
pub fn flip(img: &mut Pixels) {
    img.0.reverse();
}

/// Rotate a square image 90 degrees clockwise. Returns `false` and changes nothing for an
/// image that is not square.
pub fn rotate(img: &mut Pixels) -> bool {
    let n = img.width();
    if n != img.height() {
        return false;
    }

    let rows: Vec<Vec<char>> = img.0.iter().map(|r| r.chars().collect()).collect();
    img.0 = (0..n)
        .map(|y| {
            (0..n)
                .map(|x| {
                    rows.get(n - 1 - x)
                        .and_then(|r| r.get(y))
                        .copied()
                        .unwrap_or('0')
                })
                .collect()
        })
        .collect();
    true
}

/// Scroll the image one pixel to the left; the first column wraps to the right.
pub fn scroll_left(img: &mut Pixels) {
    for row in &mut img.0 {
        if !row.is_empty() {
            let first = row.remove(0);
            row.push(first);
        }
    }
}

/// Scroll the image one pixel up; the first row wraps to the bottom.
pub fn scroll_up(img: &mut Pixels) {
    if !img.0.is_empty() {
        img.0.rotate_left(1);
    }
}

/// Move the image `dx` pixels right and `dy` pixels down. Pixels that move out are lost;
/// new pixels are `fill`.
pub fn shift(img: &mut Pixels, dx: isize, dy: isize, fill: u8) {
    let (w, h) = (img.width(), img.height());
    let old = img.clone();
    for y in 0..h {
        for x in 0..w {
            let from = x
                .checked_add_signed(-dx)
                .zip(y.checked_add_signed(-dy))
                .and_then(|(sx, sy)| old.get(sx, sy));
            img.set(x, y, from.unwrap_or(fill));
        }
    }
}

/// Make the other frame pieces of the same kind from piece `k`: a corner makes all four
/// corners, an edge all four edges, by mirror and transpose. Pieces are numbered as in
/// [`Hud::frame`]: 0 top-left, 1 top, 2 top-right, 3 left, 4 right, 5 bottom-left,
/// 6 bottom, 7 bottom-right. Does nothing for a missing piece or a non-square tile.
pub fn mirror_frame(hud: &mut Hud, k: usize) {
    let Some(src) = hud.frame.get(k).cloned() else {
        return;
    };
    if src.width() != src.height() || hud.frame.len() < 8 {
        return;
    }

    let h = |mut p: Pixels| {
        mirror(&mut p);
        p
    };
    let v = |mut p: Pixels| {
        flip(&mut p);
        p
    };
    let t = |mut p: Pixels| {
        rotate(&mut p);
        mirror(&mut p);
        p
    };

    let set: [(usize, Pixels); 4] = if matches!(k, 0 | 2 | 5 | 7) {
        let tl = match k {
            0 => src,
            2 => h(src),
            5 => v(src),
            _ => h(v(src)),
        };
        [
            (0, tl.clone()),
            (2, h(tl.clone())),
            (5, v(tl.clone())),
            (7, h(v(tl))),
        ]
    } else {
        let top = match k {
            1 => src,
            6 => v(src),
            3 => t(src),
            _ => t(h(src)),
        };
        [
            (1, top.clone()),
            (6, v(top.clone())),
            (3, t(top.clone())),
            (4, h(t(top))),
        ]
    };

    for (i, p) in set {
        if let Some(slot) = hud.frame.get_mut(i) {
            *slot = p;
        }
    }
}

/// The palette slot whose 8-bit colour is closest to `rgb`, by squared distance.
#[must_use]
pub fn nearest(palette: &Palette, max: u8, rgb: [u8; 3]) -> u8 {
    let dist = |slot: u8| -> u32 {
        let c = palette.rgb8(slot, max);
        c.iter()
            .zip(rgb)
            .map(|(&a, b)| u32::from(a.abs_diff(b)).pow(2))
            .sum()
    };
    let slots = u8::try_from(palette.colors.len().min(16)).unwrap_or(16);

    (0..slots).min_by_key(|&s| dist(s)).unwrap_or(0)
}

/// The image as a hit flash shows it: every opaque pixel in the brightest slot.
#[must_use]
pub fn flash(img: &Pixels, palette: &Palette) -> Pixels {
    let c = Pixels::char_of(palette.brightest()).to_string();
    Pixels(
        img.0
            .iter()
            .map(|r| {
                r.chars()
                    .map(|ch| if ch == '.' { ".".to_owned() } else { c.clone() })
                    .collect()
            })
            .collect(),
    )
}

/// Whether an RGBA pixel counts as transparent: alpha below 128, or magenta.
#[must_use]
pub fn is_clear(px: [u8; 4]) -> bool {
    let [r, g, b, a] = px;
    a < 128 || (r > 200 && g < 60 && b > 200)
}

/// Pixels from `w` by `h` RGBA bytes, each matched to the nearest palette slot.
///
/// With `transparent`, clear pixels (see [`is_clear`]) become [`TRANSPARENT`]. Missing bytes
/// read as black.
#[must_use]
pub fn from_rgba(
    rgba: &[u8],
    w: usize,
    h: usize,
    palette: &Palette,
    max: u8,
    transparent: bool,
) -> Pixels {
    let mut img = Pixels::filled(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let px = rgba
                .get(i..i + 4)
                .and_then(|s| <[u8; 4]>::try_from(s).ok())
                .unwrap_or([0, 0, 0, 255]);
            let v = if transparent && is_clear(px) {
                TRANSPARENT
            } else {
                nearest(palette, max, [px[0], px[1], px[2]])
            };
            img.set(x, y, v);
        }
    }

    img
}

/// The RGBA bytes of the image. Transparent pixels are magenta with alpha 0.
#[must_use]
pub fn to_rgba(img: &Pixels, palette: &Palette, max: u8) -> Vec<u8> {
    let (w, h) = (img.width(), img.height());
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            match img.get(x, y).unwrap_or(0) {
                TRANSPARENT => out.extend_from_slice(&[255, 0, 255, 0]),
                v => {
                    out.extend_from_slice(&palette.rgb8(v, max));
                    out.push(255);
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shift moves pixels and fills the gap; pixels that move out are lost.
    #[test]
    fn shift_fills() {
        let mut img = Pixels(vec!["12".into(), "34".into()]);
        shift(&mut img, 1, 0, 0);
        assert_eq!(img.0, ["01", "03"]);
        shift(&mut img, 0, -1, 9);
        assert_eq!(img.0, ["03", "99"]);
    }

    /// A corner makes four mirrored corners; an edge makes four edges, the side edges
    /// transposed.
    #[test]
    fn mirror_frame_pieces() {
        let corner = Pixels(vec!["12".into(), "34".into()]);
        let mut hud = Hud {
            bg: Pixels::filled(2, 2, 0),
            frame: vec![Pixels::filled(2, 2, 0); 8],
            arrow: Pixels::filled(2, 2, 0),
        };
        hud.frame[2] = corner;
        mirror_frame(&mut hud, 2);
        assert_eq!(hud.frame[0].0, ["21", "43"]);
        assert_eq!(hud.frame[2].0, ["12", "34"]);
        assert_eq!(hud.frame[5].0, ["43", "21"]);
        assert_eq!(hud.frame[7].0, ["34", "12"]);

        hud.frame[1] = Pixels(vec!["56".into(), "78".into()]);
        mirror_frame(&mut hud, 1);
        assert_eq!(hud.frame[6].0, ["78", "56"]);
        assert_eq!(hud.frame[3].0, ["57", "68"]);
        assert_eq!(hud.frame[4].0, ["75", "86"]);

        let before = hud.clone();
        mirror_frame(&mut hud, 4);
        assert_eq!(hud, before, "an edge made from the others gives them back");
    }

    /// A 3 by 3 image with all different pixels.
    fn sample() -> Pixels {
        Pixels(vec!["012".into(), "345".into(), "678".into()])
    }

    /// A palette with 16 distinct colours at 3 bits per channel.
    fn palette() -> Palette {
        let colors = (0u8..16)
            .map(|i| [i % 8, (i / 2) % 8, if i < 8 { 0 } else { 7 }])
            .collect();
        Palette {
            id: "P".into(),
            colors,
            shade: (0..16).collect(),
        }
    }

    /// Four rotations, two mirrors, two flips and a full scroll each give the image back.
    #[test]
    fn transforms_round_trip() {
        let orig = sample();
        let mut img = orig.clone();
        for _ in 0..4 {
            assert!(rotate(&mut img));
        }
        assert_eq!(img, orig);

        rotate(&mut img);
        assert_eq!(img.0, ["630", "741", "852"], "clockwise");
        rotate(&mut img);
        rotate(&mut img);
        rotate(&mut img);

        mirror(&mut img);
        assert_eq!(img.0[0], "210");
        mirror(&mut img);
        flip(&mut img);
        flip(&mut img);
        for _ in 0..3 {
            scroll_left(&mut img);
            scroll_up(&mut img);
        }
        assert_eq!(img, orig);
        assert!(
            !rotate(&mut Pixels::filled(2, 3, 0)),
            "only square images rotate"
        );
    }

    /// A fill stays inside its 4-connected region.
    #[test]
    fn fill_stays_inside() {
        let mut img = Pixels(vec!["000".into(), "111".into(), "000".into()]);
        assert!(fill(&mut img, (0, 0), 5));
        assert_eq!(img.0, ["555", "111", "000"]);
        assert!(!fill(&mut img, (0, 0), 5), "same colour: no change");
        assert!(!fill(&mut img, (9, 9), 5), "outside: no change");
    }

    /// Lines and rectangles clip to the image.
    #[test]
    fn shapes_clip() {
        let mut img = Pixels::filled(4, 4, 0);
        line(&mut img, (-2, 0), (5, 0), 1);
        assert_eq!(img.0[0], "1111");
        rect(&mut img, (1, 1), (3, 3), 2);
        assert_eq!(img.0[1..], ["0222", "0202", "0222"]);
        assert_eq!(line_points((0, 0), (2, 1)).len(), 3);
    }

    /// Matching the palette's own colours gives the slots back, and transparency follows
    /// alpha and magenta only when allowed.
    #[test]
    fn rgba_round_trip() {
        let pal = palette();
        let img = Pixels(vec!["0123456789abcdef".into(), "................".into()]);
        let rgba = to_rgba(&img, &pal, 7);
        assert_eq!(from_rgba(&rgba, 16, 2, &pal, 7, true), img);

        let opaque = from_rgba(&rgba, 16, 2, &pal, 7, false);
        assert!(opaque.is_well_formed(16, 2, false));
        assert!(is_clear([255, 0, 255, 255]));
        assert!(!is_clear([255, 255, 255, 255]));
    }
}
