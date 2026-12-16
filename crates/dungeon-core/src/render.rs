//! The first-person view: a software grid raycaster that writes palette indices.
//!
//! The same frame feeds the editor preview and the player, so both show the same picture.
//! The view is [`VIEW_W`] by [`VIEW_H`] palette pixels, like the original engine.
//!
//! ```mermaid
//! graph LR
//!   A[floor and ceiling per row] --> B[walls per column, depth buffer]
//!   B --> C[sprites far to near, depth test]
//!   C --> D[to_rgba with the palette]
//! ```

pub mod screen;
pub mod sheet;
mod sprites;

pub use sprites::{Billboard, billboard, billboards_for_level};

use crate::model::{CellKind, Facing, Palette, Pixels, TRANSPARENT, Theme};

/// The width of the view in pixels.
pub const VIEW_W: usize = 128;
/// The height of the view in pixels.
pub const VIEW_H: usize = 96;
/// The distance in cells beyond which everything is black.
pub const MAX_DEPTH: f32 = 12.0;
/// Half the width of the camera plane at distance 1: the field of view is about 66 degrees.
const PLANE: f32 = 0.66;
/// How far behind the cell centre the camera stands, in cells.
const CAMERA_BACK: f32 = 0.3;

/// A view of palette indices, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The palette index of each pixel, row by row. Length [`VIEW_W`] times [`VIEW_H`].
    pub pixels: Vec<u8>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            pixels: vec![0; VIEW_W * VIEW_H],
        }
    }
}

impl Frame {
    /// Write the frame as RGBA8 into `out`, with colours of `palette` scaled from `max`.
    ///
    /// `out` must hold at least `4 * VIEW_W * VIEW_H` bytes; extra bytes stay unchanged.
    pub fn to_rgba(&self, palette: &Palette, max: u8, out: &mut [u8]) {
        let lut: Vec<[u8; 3]> = (0..16).map(|i| palette.rgb8(i, max)).collect();
        for (px, dst) in self.pixels.iter().zip(out.as_chunks_mut::<4>().0) {
            let c = lut.get(usize::from(*px)).copied().unwrap_or([0, 0, 0]);
            dst.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
}

/// The camera: a position in cell units and a view angle.
///
/// Cell `(x, y)` covers `x..x+1` and `y..y+1`. Angle 0 looks north (towards row 0), and
/// the angle grows clockwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The column position.
    pub x: f32,
    /// The row position.
    pub y: f32,
    /// The view angle in radians.
    pub angle: f32,
}

impl Camera {
    /// The camera of a hero who stands on cell `(x, y)` and faces `face`.
    #[must_use]
    pub fn at(x: u8, y: u8, face: Facing) -> Self {
        let angle = facing_angle(face);
        let (dx, dy) = (angle.sin(), -angle.cos());

        Self {
            x: f32::from(x) + 0.5 - dx * CAMERA_BACK,
            y: f32::from(y) + 0.5 - dy * CAMERA_BACK,
            angle,
        }
    }

    /// The camera part way from `self` to `to`: `t` 0 is `self`, 1 is `to`. The angle takes
    /// the short way round.
    #[must_use]
    pub fn lerp(self, to: Camera, t: f32) -> Camera {
        let t = t.clamp(0.0, 1.0);
        let mut da = (to.angle - self.angle).rem_euclid(std::f32::consts::TAU);
        if da > std::f32::consts::PI {
            da -= std::f32::consts::TAU;
        }

        Camera {
            x: self.x + (to.x - self.x) * t,
            y: self.y + (to.y - self.y) * t,
            angle: self.angle + da * t,
        }
    }

    /// The view direction as a column and row step.
    fn dir(self) -> (f32, f32) {
        (self.angle.sin(), -self.angle.cos())
    }

    /// The camera plane: the direction to the right, scaled to half the field of view.
    fn plane(self) -> (f32, f32) {
        (self.angle.cos() * PLANE, self.angle.sin() * PLANE)
    }
}

/// The view angle of a facing, in radians.
#[must_use]
pub fn facing_angle(face: Facing) -> f32 {
    f32::from(face.index()) * std::f32::consts::FRAC_PI_2
}

/// What the renderer draws: a map, its texture set and its palette.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    /// The map rows. Rows can differ from the level's map, for example after doors open.
    pub map: &'a [String],
    /// The texture set of the level.
    pub theme: &'a Theme,
    /// The palette, for the east and west wall shading.
    pub palette: &'a Palette,
}

impl Scene<'_> {
    /// What the cell at column `x` and row `y` is. Off the map is [`CellKind::Unknown`].
    fn kind(&self, x: i32, y: i32) -> CellKind<'_> {
        let ch = usize::try_from(y)
            .ok()
            .and_then(|y| self.map.get(y))
            .and_then(|row| usize::try_from(x).ok().and_then(|x| row.as_bytes().get(x)))
            .map(|&b| char::from(b));

        ch.map_or(CellKind::Unknown, |c| self.theme.cell_kind(c))
    }

    /// The floor and ceiling textures of a cell. Solid cells use the open cell that opened
    /// doors become. A `None` ceiling is open sky.
    fn flats(&self, x: i32, y: i32) -> (Option<&Pixels>, Option<&Pixels>) {
        let open = match self.kind(x, y) {
            CellKind::Open(o) => Some(o),
            _ => self.theme.opens.iter().find(|o| o.ch == self.theme.open_as),
        };
        let Some(open) = open else {
            return (None, None);
        };

        let floor = self.theme.flat(&open.floor).map(|f| &f.tex);
        let ceil = open
            .ceil
            .as_deref()
            .and_then(|c| self.theme.flat(c))
            .map(|f| &f.tex);
        (floor, ceil)
    }
}

/// Render the view of `camera` in `scene`, with `sprites`, into `frame`.
pub fn render(scene: &Scene<'_>, camera: Camera, sprites: &[Billboard<'_>], frame: &mut Frame) {
    frame.pixels.resize(VIEW_W * VIEW_H, 0);
    draw_flats(scene, camera, frame);
    let depth = draw_walls(scene, camera, frame);
    sprites::draw(camera, sprites, &depth, frame);
}

/// The projection scale: the screen height in pixels of a 1-cell-tall wall at distance 1.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "VIEW_W is 128, exact in f32"
)]
fn projection() -> f32 {
    VIEW_W as f32 / 2.0 / PLANE
}

/// The camera-space x of screen column `x`: -1 at the left edge, 1 at the right edge.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "x < VIEW_W = 128, exact in f32"
)]
fn column_x(x: usize) -> f32 {
    2.0 * (x as f32 + 0.5) / VIEW_W as f32 - 1.0
}

/// The texel of `tex` at the fractional position `(u, v)`, both wrapped into `0.0..1.0`.
fn sample(tex: &Pixels, u: f32, v: f32) -> u8 {
    let col = texel_index(u, tex.width());
    let row = texel_index(v, tex.height());
    tex.get(col, row).unwrap_or(0)
}

/// The index of the texel at the fractional position `t` in a row of `n` texels.
///
/// `t` is wrapped into `0.0..1.0` first; NaN maps to 0.
fn texel_index(t: f32, n: usize) -> usize {
    let frac = t.rem_euclid(1.0);
    let frac = if frac.is_finite() { frac } else { 0.0 };

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "frac is in 0.0..1.0 and n is a texture size far below 2^24, so the product is a small non-negative value"
    )]
    let i = (frac * n as f32) as usize;

    i.min(n.saturating_sub(1))
}

/// Draw the floor and ceiling of every row, with the sky where a cell has no ceiling.
fn draw_flats(scene: &Scene<'_>, camera: Camera, frame: &mut Frame) {
    let (dx, dy) = camera.dir();
    let (px, py) = camera.plane();
    let half = VIEW_H / 2;
    let proj = projection();

    for row in 0..half {
        let row_dist = row_distance(row, half, proj);
        let floor_y = VIEW_H - 1 - row;
        for x in 0..VIEW_W {
            let cx = column_x(x);
            let wx = camera.x + row_dist * (dx + px * cx);
            let wy = camera.y + row_dist * (dy + py * cx);
            let (floor, ceil) = flats_at(scene, wx, wy, row_dist);

            frame.pixels[floor_y * VIEW_W + x] = floor;
            frame.pixels[row * VIEW_W + x] = ceil.unwrap_or_else(|| sky(scene, camera, x, row));
        }
    }
}

/// The distance to the floor seen in the screen row `row` counted from the top or bottom
/// edge, for a view of `half` rows above the horizon.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "row < half <= 48, exact in f32"
)]
fn row_distance(row: usize, half: usize, proj: f32) -> f32 {
    let from_horizon = half as f32 - row as f32 - 0.5;
    0.5 * proj / from_horizon
}

/// The floor and ceiling pixels at the world position `(wx, wy)`. A `None` ceiling is sky.
fn flats_at(scene: &Scene<'_>, wx: f32, wy: f32, dist: f32) -> (u8, Option<u8>) {
    if dist > MAX_DEPTH {
        return (0, Some(0));
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::as_conversions,
        reason = "dist <= MAX_DEPTH, so the floors are within a few cells of the camera and fit in i32"
    )]
    let (cx, cy) = (wx.floor() as i32, wy.floor() as i32);
    let (floor, ceil) = scene.flats(cx, cy);
    let f = floor.map_or(0, |t| sample(t, wx, wy));
    let c = ceil.map(|t| sample(t, wx, wy));

    (f, c)
}

/// The sky pixel for screen column `x` and row `row`. The sky turns with the camera: one
/// full turn scrolls it once.
fn sky(scene: &Scene<'_>, camera: Camera, x: usize, row: usize) -> u8 {
    let tex = &scene.theme.sky;

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "x < 128 and the sky width is a small texture size, exact in f32"
    )]
    let u = camera.angle / std::f32::consts::TAU + x as f32 / tex.width().max(1) as f32;

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "row < 48 and the sky height is a small texture size, exact in f32"
    )]
    let v = row as f32 / tex.height().max(1) as f32;

    sample(tex, u, v)
}

/// One wall hit of a ray.
struct Hit {
    /// The perpendicular distance to the wall.
    dist: f32,
    /// The texture column, 0.0 to 1.0.
    u: f32,
    /// The ray crossed a vertical grid line: the wall faces east or west.
    east_west: bool,
    /// The column of the hit cell.
    cx: i32,
    /// The row of the hit cell.
    cy: i32,
}

/// Draw the wall of every column and return the depth of each column.
fn draw_walls(scene: &Scene<'_>, camera: Camera, frame: &mut Frame) -> Vec<f32> {
    let mut depth = vec![MAX_DEPTH; VIEW_W];
    let (dx, dy) = camera.dir();
    let (px, py) = camera.plane();

    for (x, d) in depth.iter_mut().enumerate() {
        let cx = column_x(x);
        let ray = (dx + px * cx, dy + py * cx);
        let Some(hit) = cast(scene, camera, ray) else {
            continue;
        };

        *d = hit.dist;
        draw_wall_column(scene, &hit, x, frame);
    }

    depth
}

/// Walk a ray through the grid until it hits a solid cell within [`MAX_DEPTH`].
///
/// This is the DDA of Amanatides and Woo. The walk takes at most about `2 * MAX_DEPTH`
/// steps, because each step moves to the next grid line.
fn cast(scene: &Scene<'_>, camera: Camera, (rx, ry): (f32, f32)) -> Option<Hit> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::as_conversions,
        reason = "camera positions are map coordinates, far inside the i32 range"
    )]
    let (mut mx, mut my) = (camera.x.floor() as i32, camera.y.floor() as i32);
    let ddx = if rx == 0.0 {
        f32::INFINITY
    } else {
        (1.0 / rx).abs()
    };
    let ddy = if ry == 0.0 {
        f32::INFINITY
    } else {
        (1.0 / ry).abs()
    };
    let (sx, mut side_x) = axis_start(camera.x, rx, ddx);
    let (sy, mut side_y) = axis_start(camera.y, ry, ddy);

    loop {
        let east_west = side_x < side_y;
        let dist = if east_west { side_x } else { side_y };
        if dist > MAX_DEPTH {
            return None;
        }

        if east_west {
            side_x += ddx;
            mx += sx;
        } else {
            side_y += ddy;
            my += sy;
        }

        let kind = scene.kind(mx, my);
        if kind.is_solid() || kind == CellKind::Unknown {
            let along = if east_west {
                camera.y + dist * ry
            } else {
                camera.x + dist * rx
            };
            let mut u = along - along.floor();
            if (east_west && rx < 0.0) || (!east_west && ry > 0.0) {
                u = 1.0 - u;
            }

            return Some(Hit {
                dist,
                u,
                east_west,
                cx: mx,
                cy: my,
            });
        }
    }
}

/// The step direction and the distance to the first grid line of one axis of a ray.
fn axis_start(pos: f32, r: f32, delta: f32) -> (i32, f32) {
    if r < 0.0 {
        (-1, (pos - pos.floor()) * delta)
    } else {
        (1, (pos.floor() + 1.0 - pos) * delta)
    }
}

/// Draw the wall slice of one column.
fn draw_wall_column(scene: &Scene<'_>, hit: &Hit, x: usize, frame: &mut Frame) {
    let kind = scene.kind(hit.cx, hit.cy);
    let tex = scene.theme.wall_texture(kind);
    let height = projection() / hit.dist.max(0.01);
    let top = half_f32() - height / 2.0;

    for y in 0..VIEW_H {
        #[expect(
            clippy::cast_precision_loss,
            clippy::as_conversions,
            reason = "y < VIEW_H = 96, exact in f32"
        )]
        let v = (y as f32 + 0.5 - top) / height;
        if !(0.0..1.0).contains(&v) {
            continue;
        }

        let texel = tex.map_or(0, |t| sample(t, hit.u, v));
        let shaded = if hit.east_west {
            scene.palette.shaded(texel)
        } else {
            texel
        };
        frame.pixels[y * VIEW_W + x] = shaded;
    }
}

/// Half the view height, as a float.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "VIEW_H is 96, exact in f32"
)]
fn half_f32() -> f32 {
    VIEW_H as f32 / 2.0
}

/// Whether a sprite pixel is transparent.
fn is_clear(px: u8) -> bool {
    px == TRANSPARENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::import_upstream_json;

    /// The start view of the sample shows more than a few colours, and turning changes it.
    #[test]
    fn sample_start_view() {
        let p = import_upstream_json(include_str!("../../../tests/fixtures/default.json"))
            .expect("the sample imports");
        let level = p.level(&p.start.level).expect("the start level exists");
        let scene = Scene {
            map: &level.map,
            theme: p.theme(&level.theme).expect("the theme exists"),
            palette: p.palette(&level.palette).expect("the palette exists"),
        };
        let sprites = billboards_for_level(&p, level);
        let mut a = Frame::default();
        let mut b = Frame::default();

        render(
            &scene,
            Camera::at(p.start.x, p.start.y, p.start.face),
            &sprites,
            &mut a,
        );
        render(
            &scene,
            Camera::at(p.start.x, p.start.y, p.start.face.right()),
            &sprites,
            &mut b,
        );

        let mut colours: Vec<u8> = a.pixels.clone();
        colours.sort_unstable();
        colours.dedup();
        assert!(colours.len() >= 4, "{colours:?}");
        assert_ne!(a, b);
    }

    /// Camera interpolation takes the short way round.
    #[test]
    fn lerp_short_way() {
        let a = Camera::at(1, 1, Facing::N);
        let b = Camera::at(1, 1, Facing::W);
        let mid = a.lerp(b, 0.5);

        assert!(
            (mid.angle + std::f32::consts::FRAC_PI_4).abs() < 1e-5,
            "{}",
            mid.angle
        );
    }
}
