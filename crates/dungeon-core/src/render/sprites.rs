//! Billboard sprites: objects and scenery that always face the camera.

use super::{Camera, Frame, MAX_DEPTH, VIEW_H, VIEW_W, half_f32, is_clear, projection, sample};
use crate::model::{Level, Pixels, Project};

/// A sprite at a place on the map.
#[derive(Debug, Clone, Copy)]
pub struct Billboard<'a> {
    /// The column position of its centre.
    pub x: f32,
    /// The row position of its centre.
    pub y: f32,
    /// The sprite image. Transparent pixels show what is behind.
    pub pixels: &'a Pixels,
    /// The height as a part of the wall height.
    pub height: f32,
    /// The lift above the floor as a part of the wall height.
    pub lift: f32,
}

/// The billboards of the objects and scenery of `level`, as the level starts.
#[must_use]
pub fn billboards_for_level<'a>(project: &'a Project, level: &Level) -> Vec<Billboard<'a>> {
    let objects = level.objects.iter().map(|o| (o.kind.as_str(), o.x, o.y));
    let scenery = level.decor.iter().map(|d| (d.kind.as_str(), d.x, d.y));

    objects
        .chain(scenery)
        .filter_map(|(kind, x, y)| billboard(project, kind, x, y))
        .collect()
}

/// The billboard of the kind `kind` on cell `(x, y)`, or `None` for an unknown kind.
#[must_use]
pub fn billboard<'a>(project: &'a Project, kind: &str, x: u8, y: u8) -> Option<Billboard<'a>> {
    let k = project.kind(kind)?;
    let (height, lift) = project
        .size(k.size())
        .map_or((0.8, 0.0), |s| (s.height, s.lift));

    Some(Billboard {
        x: f32::from(x) + 0.5,
        y: f32::from(y) + 0.5,
        pixels: k.sprite(),
        height,
        lift,
    })
}

/// A billboard in camera space.
struct Placed<'a> {
    /// The billboard.
    b: &'a Billboard<'a>,
    /// The depth along the view direction.
    depth: f32,
    /// The screen column of its centre.
    screen_x: f32,
}

/// Draw `sprites` far to near, behind walls closer than them.
pub(super) fn draw(camera: Camera, sprites: &[Billboard<'_>], depth: &[f32], frame: &mut Frame) {
    let mut placed: Vec<Placed<'_>> = sprites.iter().filter_map(|b| place(camera, b)).collect();
    placed.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    for p in &placed {
        draw_one(p, depth, frame);
    }
}

/// Transform a billboard into camera space, or `None` when it is behind the camera or too
/// far away.
fn place<'a>(camera: Camera, b: &'a Billboard<'a>) -> Option<Placed<'a>> {
    let (dx, dy) = camera.dir();
    let (px, py) = camera.plane();
    let (rx, ry) = (b.x - camera.x, b.y - camera.y);
    let det = px * dy - dx * py;
    let inv = 1.0 / det;
    let side = inv * (dy * rx - dx * ry);
    let depth = inv * (-py * rx + px * ry);

    if depth <= 0.1 || depth > MAX_DEPTH {
        return None;
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "VIEW_W is 128, exact in f32"
    )]
    let screen_x = VIEW_W as f32 / 2.0 * (1.0 + side / depth);

    Some(Placed { b, depth, screen_x })
}

/// Draw one billboard column by column, skipping columns behind a nearer wall.
fn draw_one(p: &Placed<'_>, depth: &[f32], frame: &mut Frame) {
    let wall = projection() / p.depth;
    let size = wall * p.b.height;
    let floor_y = half_f32() + wall / 2.0;
    let bottom = floor_y - wall * p.b.lift;
    let (top, left) = (bottom - size, p.screen_x - size / 2.0);

    for x in pixel_span(left, size, VIEW_W) {
        if depth.get(x).is_some_and(|&d| d < p.depth) {
            continue;
        }

        let u = (pixel_centre(x) - left) / size;
        for y in pixel_span(top, size, VIEW_H) {
            let v = (pixel_centre(y) - top) / size;
            let texel = sample(p.b.pixels, u, v);
            if !is_clear(texel) {
                frame.pixels[y * VIEW_W + x] = texel;
            }
        }
    }
}

/// The centre of pixel `i` as a float.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "i is a screen coordinate below 128, exact in f32"
)]
fn pixel_centre(i: usize) -> f32 {
    i as f32 + 0.5
}

/// The pixels from `start` to `start + len` that are on a screen axis of `n` pixels.
fn pixel_span(start: f32, len: f32, n: usize) -> std::ops::Range<usize> {
    let clamp = |v: f32| -> usize {
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::as_conversions,
            reason = "v is clamped to 0..=n with n <= 128 before the cast"
        )]
        let i = v.clamp(0.0, n as f32) as usize;
        i
    };

    clamp(start.ceil())..clamp((start + len).ceil())
}
