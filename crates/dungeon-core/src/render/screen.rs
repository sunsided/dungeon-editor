//! The whole game screen: the view (or the automap, or the title picture), the battle
//! enemies, the title and ending overlays and the HUD tiles, as RGBA pixels.
//!
//! The screen is [`SCREEN_PX_W`] by [`SCREEN_PX_H`] pixels: 32 by 28 HUD tiles of 8 by 8.
//! The 128 by 96 view fills the top 24 tile rows at twice its size.

use crate::game::{Lineup, Mini, Overlay, Pose, Run, Tile, TileMap, View};
use crate::model::{CellKind, Facing, Font, Palette, Pixels, Project, TRANSPARENT};
use crate::screens::{SCREEN_H, SCREEN_W};

use super::{Billboard, Frame, Scene, VIEW_H, VIEW_W, billboard, render};

/// The screen width in pixels.
pub const SCREEN_PX_W: usize = SCREEN_W * 8;

/// The screen height in pixels.
pub const SCREEN_PX_H: usize = SCREEN_H * 8;

/// The automap rows around the hero.
const AUTOMAP_ROWS: usize = 24;

/// The enemy column centres in view pixels, by group size.
const LINE_X: [[usize; 3]; 3] = [[64, 0, 0], [40, 88, 0], [24, 64, 104]];

/// The enemy heights in view pixels, by group size.
const LINE_H: [usize; 3] = [80, 64, 52];

/// An RGBA image.
struct Canvas {
    /// The width in pixels.
    w: usize,
    /// The height in pixels.
    h: usize,
    /// The pixels, row by row, 4 bytes each.
    px: Vec<u8>,
}

impl Canvas {
    /// A black image of `w` by `h` pixels.
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![0; w * h * 4],
        }
    }

    /// Set pixel `(x, y)`. Does nothing outside the image.
    fn put(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        if x >= self.w || y >= self.h {
            return;
        }

        let i = (y * self.w + x) * 4;
        if let Some(p) = self.px.get_mut(i..i + 4) {
            p.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }

    /// Fill a `scale` by `scale` block at `(x, y)` times `scale`.
    fn block(&mut self, x: usize, y: usize, scale: usize, rgb: [u8; 3]) {
        for dy in 0..scale {
            for dx in 0..scale {
                self.put(x * scale + dx, y * scale + dy, rgb);
            }
        }
    }

    /// Draw `pixels` with its top-left corner at `at`, each pixel `scale` by `scale`.
    /// Transparent pixels leave the image as it is.
    fn blit(&mut self, pixels: &Pixels, pal: &Palette, max: u8, at: (usize, usize), scale: usize) {
        for row in 0..pixels.height() {
            for col in 0..pixels.width() {
                let Some(slot) = pixels.get(col, row).filter(|&s| s != TRANSPARENT) else {
                    continue;
                };
                for dy in 0..scale {
                    for dx in 0..scale {
                        self.put(
                            at.0 + col * scale + dx,
                            at.1 + row * scale + dy,
                            pal.rgb8(slot, max),
                        );
                    }
                }
            }
        }
    }
}

/// Draw the whole screen of `view` at tick `now` into `out` as RGBA bytes.
///
/// `out` is resized to `SCREEN_PX_W * SCREEN_PX_H * 4` bytes.
pub fn compose(p: &Project, view: &View, now: u64, out: &mut Vec<u8>) {
    let mut canvas = Canvas::new(SCREEN_PX_W, SCREEN_PX_H);
    let max = p.limits.color_max();

    if let (Some(pal), Some(run)) = (p.palette(&view.palette), view.run.as_ref()) {
        let small = view_image(p, view, run, pal, now);
        for y in 0..VIEW_H {
            for x in 0..VIEW_W {
                let i = (y * VIEW_W + x) * 4;
                let rgb = small
                    .px
                    .get(i..i + 3)
                    .map_or([0; 3], |c| [c[0], c[1], c[2]]);
                canvas.block(x, y, 2, rgb);
            }
        }
    }

    draw_hud(p, view, max, &mut canvas);
    *out = canvas.px;
}

/// The 128 by 96 picture under the HUD.
fn view_image(p: &Project, view: &View, run: &Run, pal: &Palette, now: u64) -> Canvas {
    let max = p.limits.color_max();
    if view.automap {
        return automap(p, run, max);
    }

    if view.overlay == Some(Overlay::Picture)
        && let Some(pic) = p.title.picture.as_ref()
    {
        let mut c = Canvas::new(VIEW_W, VIEW_H);
        c.blit(pic, pal, max, (0, 0), 1);
        return c;
    }

    let mut frame = Frame::default();
    draw_world(p, view, run, now, &mut frame);
    if let Some(l) = &view.lineup {
        draw_lineup(p, l, pal, &mut frame);
    }

    let mut c = Canvas::new(VIEW_W, VIEW_H);
    frame.to_rgba(pal, max, &mut c.px);
    draw_overlay(p, view.overlay, pal, max, &mut c);
    c
}

/// The level map as the hero sees it now: opened cells are open.
fn live_map(p: &Project, run: &Run) -> Vec<String> {
    let Some(level) = p.levels.get(run.level) else {
        return Vec::new();
    };
    let open = p.theme(&level.theme).map_or('.', |t| t.open_as);

    level
        .map
        .iter()
        .enumerate()
        .map(|(y, row)| {
            row.chars()
                .enumerate()
                .map(|(x, ch)| {
                    let cell = u8::try_from(x)
                        .ok()
                        .zip(u8::try_from(y).ok())
                        .map(|(x, y)| crate::model::Cell::new(x, y));
                    if cell.is_some_and(|c| run.is_open(run.level, c)) {
                        open
                    } else {
                        ch
                    }
                })
                .collect()
        })
        .collect()
}

/// Render the 3D view with the live objects and the scenery.
fn draw_world(p: &Project, view: &View, run: &Run, now: u64, frame: &mut Frame) {
    let Some(level) = p.levels.get(run.level) else {
        return;
    };
    let (Some(theme), Some(pal)) = (p.theme(&level.theme), p.palette(&view.palette)) else {
        return;
    };

    let map = live_map(p, run);
    let scene = Scene {
        map: &map,
        theme,
        palette: pal,
    };
    let mut sprites: Vec<Billboard<'_>> = run
        .objects
        .iter()
        .filter(|o| !o.gone && o.level == run.level)
        .filter_map(|o| billboard(p, &o.kind, o.at.x, o.at.y))
        .collect();
    sprites.extend(
        level
            .decor
            .iter()
            .filter_map(|d| billboard(p, &d.kind, d.x, d.y)),
    );

    let camera = if view.lineup.is_some() {
        view.motion.to
    } else {
        view.motion.at(now)
    };
    render(&scene, camera, &sprites, frame);
}

/// Draw the battle enemies large in front of the view.
fn draw_lineup(p: &Project, lineup: &Lineup, pal: &Palette, frame: &mut Frame) {
    let Some(m) = p.monsters.iter().find(|m| m.id == lineup.kind) else {
        return;
    };
    let n = lineup.foes.len().clamp(1, 3);
    let size = LINE_H[n - 1];
    let flash = pal.brightest();

    for (i, foe) in lineup.foes.iter().enumerate().take(3) {
        let Some(pose) = foe else {
            continue;
        };
        let sprite = if *pose == Pose::Strike {
            &m.strike
        } else {
            &m.idle
        };
        let cx = LINE_X[n - 1][i];
        let left = cx.saturating_sub(size / 2);
        let top = VIEW_H.saturating_sub(size + 4);
        let paint = |slot: u8| if *pose == Pose::Flash { flash } else { slot };
        scale_sprite(sprite, (left, top), size, frame, paint);

        if lineup.arrow == Some(i) {
            draw_arrow(p, (cx, top.saturating_sub(10)), frame);
        }
    }
}

/// Draw `sprite` scaled to `size` square view pixels at `at`, painting slots with `paint`.
fn scale_sprite(
    sprite: &Pixels,
    at: (usize, usize),
    size: usize,
    frame: &mut Frame,
    paint: impl Fn(u8) -> u8,
) {
    let (sw, sh) = (sprite.width().max(1), sprite.height().max(1));
    for y in 0..size {
        for x in 0..size {
            let Some(slot) = sprite
                .get(x * sw / size, y * sh / size)
                .filter(|&s| s != TRANSPARENT)
            else {
                continue;
            };
            let (px, py) = (at.0 + x, at.1 + y);
            if px < VIEW_W
                && py < VIEW_H
                && let Some(dst) = frame.pixels.get_mut(py * VIEW_W + px)
            {
                *dst = paint(slot);
            }
        }
    }
}

/// Draw the target arrow centred on `at`, in view pixels.
fn draw_arrow(p: &Project, at: (usize, usize), frame: &mut Frame) {
    let arrow = &p.hud.arrow;
    let left = at.0.saturating_sub(arrow.width() / 2);
    scale_sprite(arrow, (left, at.1), arrow.width().max(8), frame, |s| s);
}

/// Draw the title or ending overlay over the view.
fn draw_overlay(p: &Project, overlay: Option<Overlay>, pal: &Palette, max: u8, c: &mut Canvas) {
    match overlay {
        Some(Overlay::Logo) => {
            for (i, line) in p.text.logo.iter().enumerate() {
                draw_big_text(&p.font, pal, max, line, 10 + i * 20, c);
            }
        }
        Some(Overlay::Image) => {
            if let Some(img) = p.title.image.as_ref() {
                c.blit(img, pal, max, (0, 0), 2);
            }
        }
        Some(Overlay::TheEnd) => draw_big_text(&p.font, pal, max, &p.text.the_end, 10, c),
        _ => {}
    }
}

/// Draw `text` centred at row `y` with the font at twice its size.
fn draw_big_text(font: &Font, pal: &Palette, max: u8, text: &str, y: usize, c: &mut Canvas) {
    let width = text.chars().count() * 16;
    let left = VIEW_W.saturating_sub(width) / 2;
    for (i, ch) in text.chars().enumerate() {
        if let Some(g) = font.glyphs.get(&ch) {
            draw_glyph(g, font, pal, max, (left + i * 16, y), 2, false, c);
        }
    }
}

/// Draw one glyph at `at` with pixels `scale` big: set pixels in the text colour, a shadow
/// below right, and with `solid` the background colour elsewhere.
#[expect(
    clippy::too_many_arguments,
    reason = "a drawing primitive: each argument is one property of the glyph"
)]
fn draw_glyph(
    g: &Pixels,
    font: &Font,
    pal: &Palette,
    max: u8,
    at: (usize, usize),
    scale: usize,
    solid: bool,
    c: &mut Canvas,
) {
    let set = |x: usize, y: usize| g.get(x, y).is_some_and(|v| v != 0 && v != TRANSPARENT);
    for y in 0..8 {
        for x in 0..8 {
            let shadow = x > 0 && y > 0 && set(x - 1, y - 1) && font.shadow.is_some();
            let slot = if set(x, y) {
                Some(font.fg)
            } else if shadow {
                font.shadow
            } else if solid {
                Some(font.bg)
            } else {
                None
            };

            if let Some(slot) = slot {
                for dy in 0..scale {
                    for dx in 0..scale {
                        c.put(
                            at.0 + x * scale + dx,
                            at.1 + y * scale + dy,
                            pal.rgb8(slot, max),
                        );
                    }
                }
            }
        }
    }
}

/// The colour that stands for a map character on the automap and the minimap: the mean
/// colour of its texture.
fn cell_colour(p: &Project, run: &Run, kind: CellKind<'_>, pal: &Palette, max: u8) -> [u8; 3] {
    let Some(theme) = p.levels.get(run.level).and_then(|l| p.theme(&l.theme)) else {
        return [0; 3];
    };
    let tex = match kind {
        CellKind::Open(o) => theme.flat(&o.floor).map(|f| &f.tex),
        other => theme.wall_texture(other),
    };

    tex.map_or([128; 3], |t| mean_colour(t, pal, max))
}

/// The mean colour of the opaque pixels of `t`.
fn mean_colour(t: &Pixels, pal: &Palette, max: u8) -> [u8; 3] {
    let mut sum = [0u32; 3];
    let mut n = 0u32;
    for y in 0..t.height() {
        for x in 0..t.width() {
            if let Some(slot) = t.get(x, y).filter(|&s| s != TRANSPARENT) {
                let rgb = pal.rgb8(slot, max);
                for (s, v) in sum.iter_mut().zip(rgb) {
                    *s += u32::from(v);
                }

                n += 1;
            }
        }
    }

    sum.map(|s| u8::try_from(s / n.max(1)).unwrap_or(255))
}

/// The automap: the rows around the hero, 4 by 4 view pixels per cell.
fn automap(p: &Project, run: &Run, max: u8) -> Canvas {
    let mut c = Canvas::new(VIEW_W, VIEW_H);
    let Some(level) = p.levels.get(run.level) else {
        return c;
    };
    let (Some(theme), Some(pal)) = (p.theme(&level.theme), p.palette(&level.palette)) else {
        return c;
    };
    let map = live_map(p, run);
    let rows = map.len();
    let top = usize::from(run.at.y)
        .saturating_sub(AUTOMAP_ROWS / 2)
        .min(rows.saturating_sub(AUTOMAP_ROWS));

    for r in 0..AUTOMAP_ROWS {
        let Some(row) = map.get(top + r) else {
            break;
        };
        for (x, ch) in row.chars().enumerate() {
            let Some(cell) = u8::try_from(x)
                .ok()
                .zip(u8::try_from(top + r).ok())
                .map(|(x, y)| crate::model::Cell::new(x, y))
            else {
                continue;
            };
            let kind = theme.cell_kind(ch);
            if !is_known(run, cell, kind.is_solid()) {
                continue;
            }

            let rgb = cell_colour(p, run, kind, pal, max);
            fill_cell(&mut c, x, r, rgb);
        }
    }

    let hero_row = usize::from(run.at.y).saturating_sub(top);
    fill_cell(&mut c, usize::from(run.at.x), hero_row, [255, 255, 255]);
    mark_facing(&mut c, usize::from(run.at.x), hero_row, run.face);
    c
}

/// Whether the automap shows `cell`: visited, or a wall next to a visited cell.
fn is_known(run: &Run, cell: crate::model::Cell, solid: bool) -> bool {
    if run.is_visited(run.level, cell) {
        return true;
    }

    solid
        && Facing::ALL
            .into_iter()
            .filter_map(|f| cell.step(f))
            .any(|n| run.is_visited(run.level, n))
}

/// Fill automap cell `(x, r)` with `rgb`.
fn fill_cell(c: &mut Canvas, x: usize, r: usize, rgb: [u8; 3]) {
    for dy in 0..4 {
        for dx in 0..4 {
            c.put(x * 4 + dx, r * 4 + dy, rgb);
        }
    }
}

/// A red mark on the side of the hero's cell that the hero faces.
fn mark_facing(c: &mut Canvas, x: usize, r: usize, face: Facing) {
    let red = [255, 0, 0];
    let (bx, by) = (x * 4, r * 4);
    let points = match face {
        Facing::N => [(1, 0), (2, 0)],
        Facing::E => [(3, 1), (3, 2)],
        Facing::S => [(1, 3), (2, 3)],
        Facing::W => [(0, 1), (0, 2)],
    };
    for (dx, dy) in points {
        c.put(bx + dx, by + dy, red);
    }
}

/// Draw the HUD tiles of `view`.
fn draw_hud(p: &Project, view: &View, max: u8, c: &mut Canvas) {
    draw_tiles(p, &view.hud, max, c);
}

/// Draw the tiles of `map` in the HUD palette. Holes stay as they are.
fn draw_tiles(p: &Project, map: &TileMap, max: u8, c: &mut Canvas) {
    let Some(pal) = p.palette(&p.hud_palette).or_else(|| p.palettes.first()) else {
        return;
    };

    for ty in 0..SCREEN_H {
        for tx in 0..SCREEN_W {
            let at = (tx * 8, ty * 8);
            match map.get(tx, ty) {
                Tile::Hole => {}
                Tile::Bg => c.blit(&p.hud.bg, pal, max, at, 1),
                Tile::Glyph(ch) => {
                    c.blit(&p.hud.bg, pal, max, at, 1);
                    if let Some(g) = p.font.glyphs.get(&ch) {
                        draw_glyph(g, &p.font, pal, max, at, 1, false, c);
                    }
                }
                Tile::Frame(n) => {
                    if let Some(t) = p.hud.frame.get(usize::from(n)) {
                        c.blit(t, pal, max, at, 1);
                    }
                }
                Tile::Mini(m) => draw_mini(m, at, c),
            }
        }
    }
}

/// The top-left `cols` by `rows` tiles of `map` in the HUD palette, as RGBA bytes of
/// `cols * 8` by `rows * 8` pixels. Holes are black. The size is cut to the screen.
#[must_use]
pub fn tiles_rgba(p: &Project, map: &TileMap, cols: usize, rows: usize) -> Vec<u8> {
    let (cols, rows) = (cols.min(SCREEN_W), rows.min(SCREEN_H));
    let mut full = Canvas::new(SCREEN_PX_W, SCREEN_PX_H);
    draw_tiles(p, map, p.limits.color_max(), &mut full);

    let row_bytes = cols * 8 * 4;
    let mut out = Vec::with_capacity(row_bytes * rows * 8);
    for y in 0..rows * 8 {
        let start = y * SCREEN_PX_W * 4;
        out.extend_from_slice(full.px.get(start..start + row_bytes).unwrap_or(&[]));
    }

    out
}

/// Draw one minimap tile.
fn draw_mini(m: Mini, at: (usize, usize), c: &mut Canvas) {
    let rgb = match m {
        Mini::Floor => [96, 96, 96],
        Mini::Wall => [200, 200, 200],
        Mini::Door => [170, 110, 40],
        Mini::Locked => [220, 180, 40],
        Mini::Stairs => [80, 160, 255],
        Mini::Hero(_) => [255, 255, 255],
    };
    for y in 0..8 {
        for x in 0..8 {
            c.put(at.0 + x, at.1 + y, rgb);
        }
    }

    if let Mini::Hero(face) = m {
        let (dx, dy) = face.delta();
        let (cx, cy) = (at.0 + 3, at.1 + 3);
        for k in 1..4_i32 {
            let px = usize::try_from(i32::try_from(cx).unwrap_or(0) + dx * k).unwrap_or(cx);
            let py = usize::try_from(i32::try_from(cy).unwrap_or(0) + dy * k).unwrap_or(cy);
            c.put(px, py, [255, 0, 0]);
        }
    }
}
