//! The live first-person preview of the selected level, drawn by the core raycaster.
//!
//! The arrow keys walk and turn while the pointer is over the preview. Steps and turns ease
//! over [`MOVE_TIME`], as in the game.

use std::time::Instant;

use dungeon_core::model::{Cell, Facing, Start};
use dungeon_core::reach::Grid;
use dungeon_core::render::{Camera, Frame, Scene, VIEW_H, VIEW_W, billboards_for_level, render};
use game_toolkit::prelude::egui;

use super::{LevelsUi, level_and_theme, selected_cell};
use crate::state::State;

/// The time of one step or turn, in seconds.
const MOVE_TIME: f32 = 0.15;

/// The on-screen scale of the preview.
const SCALE: f32 = 3.0;

/// The hero of the preview: where it stands and the camera move in progress.
#[derive(Default)]
pub struct Preview {
    /// The level index, cell and facing, or `None` before the first frame.
    at: Option<(usize, Cell, Facing)>,
    /// The camera at the start of the current move, and the time the move started.
    from: Option<(Camera, Instant)>,
    /// The texture that shows the frame, made on first use.
    texture: Option<egui::TextureHandle>,
    /// The frame buffer, reused between frames.
    frame: Frame,
    /// The RGBA bytes of the frame, reused between frames.
    rgba: Vec<u8>,
}

impl Preview {
    /// The cell and facing of the hero, if it stands on level `level`.
    #[must_use]
    pub fn position(&self, level: usize) -> Option<(Cell, Facing)> {
        self.at.filter(|a| a.0 == level).map(|(_, c, f)| (c, f))
    }

    /// Put the hero on `cell` of level `level`, without a move.
    fn place(&mut self, level: usize, cell: Cell, face: Facing) {
        self.at = Some((level, cell, face));
        self.from = None;
    }

    /// The camera now: part way through a move, or at rest.
    fn camera(&self) -> Option<Camera> {
        let (_, cell, face) = self.at?;
        let to = Camera::at(cell.x, cell.y, face);
        let Some((from, start)) = self.from else {
            return Some(to);
        };

        let t = start.elapsed().as_secs_f32() / MOVE_TIME;
        Some(from.lerp(to, t))
    }

    /// Whether a move is in progress.
    fn is_moving(&self) -> bool {
        self.from
            .is_some_and(|(_, s)| s.elapsed().as_secs_f32() < MOVE_TIME)
    }

    /// Start a move to `cell` facing `face`, from the camera now.
    fn go(&mut self, level: usize, cell: Cell, face: Facing) {
        let from = self.camera();
        self.at = Some((level, cell, face));
        self.from = from.map(|c| (c, Instant::now()));
    }
}

/// Draw the preview and its controls.
pub fn show(ui: &mut egui::Ui, state: &State, lui: &mut LevelsUi) {
    ensure_on_level(state, &mut lui.preview);

    ui.horizontal(|ui| controls(ui, state, lui));

    let Some(image) = draw(state, &mut lui.preview) else {
        ui.label("The level cannot be drawn: check its texture set and palette.");
        return;
    };

    let texture = match &mut lui.preview.texture {
        Some(t) => {
            t.set(image, egui::TextureOptions::NEAREST);
            t.clone()
        }
        None => lui
            .preview
            .texture
            .insert(
                ui.ctx()
                    .load_texture("preview", image, egui::TextureOptions::NEAREST),
            )
            .clone(),
    };

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "VIEW_W and VIEW_H are 128 and 96: exact in f32"
    )]
    let size = egui::vec2(VIEW_W as f32, VIEW_H as f32) * SCALE;
    let r = ui.add(
        egui::Image::new(&texture)
            .fit_to_exact_size(size)
            .sense(egui::Sense::hover()),
    );
    if r.hovered() {
        walk(ui.ctx(), state, &mut lui.preview);
    }

    if lui.preview.is_moving() {
        ui.ctx().request_repaint();
    }
}

/// The buttons above the preview: stand on the selection, and test from here.
fn controls(ui: &mut egui::Ui, state: &State, lui: &mut LevelsUi) {
    let li = state.sel.level;
    ui.strong("Preview");
    let sel = selected_cell(state);
    if ui
        .add_enabled(sel.is_some(), egui::Button::new("Stand on selection"))
        .clicked()
        && let Some(cell) = sel
    {
        let face = lui.preview.position(li).map_or(Facing::N, |p| p.1);
        lui.preview.place(li, cell, face);
    }

    if let Some((cell, face)) = lui.preview.position(li)
        && let Some(level) = state.project.levels.get(li)
        && ui
            .button("Test from here")
            .on_hover_text("Play the game from the preview position")
            .clicked()
    {
        lui.test_from = Some(Start {
            level: level.id.clone(),
            x: cell.x,
            y: cell.y,
            face,
        });
    }

    ui.label(egui::RichText::new("arrows: walk / turn").weak());
}

/// Put the hero on the level when it is not there yet: at the start, or on the first
/// passable cell.
fn ensure_on_level(state: &State, preview: &mut Preview) {
    let li = state.sel.level;
    let p = &state.project;
    if preview.position(li).is_some() {
        return;
    }

    let Some(level) = p.levels.get(li) else {
        return;
    };

    if p.start.level == level.id {
        preview.place(li, p.start.cell(), p.start.face);
        return;
    }

    let first = Grid::for_level(p, level).and_then(|g| g.passable_cells().next());
    if let Some(cell) = first {
        preview.place(li, cell, Facing::S);
    }
}

/// Render the view of the hero into an egui image.
fn draw(state: &State, preview: &mut Preview) -> Option<egui::ColorImage> {
    let p = &state.project;
    let (level, theme) = level_and_theme(p, state.sel.level)?;
    let palette = p.palette(&level.palette)?;
    let camera = preview.camera()?;
    let scene = Scene {
        map: &level.map,
        theme,
        palette,
    };
    let sprites = billboards_for_level(p, level);

    render(&scene, camera, &sprites, &mut preview.frame);
    preview.rgba.resize(VIEW_W * VIEW_H * 4, 0);
    preview
        .frame
        .to_rgba(palette, p.limits.color_max(), &mut preview.rgba);

    Some(egui::ColorImage::from_rgba_unmultiplied(
        [VIEW_W, VIEW_H],
        &preview.rgba,
    ))
}

/// Walk or turn on an arrow key. A step goes only onto a passable cell.
fn walk(ctx: &egui::Context, state: &State, preview: &mut Preview) {
    let li = state.sel.level;
    let Some((cell, face)) = preview.position(li) else {
        return;
    };

    let pressed = |k| ctx.input(|i| i.key_pressed(k));
    let (target, new_face) = if pressed(egui::Key::ArrowLeft) {
        (cell, face.left())
    } else if pressed(egui::Key::ArrowRight) {
        (cell, face.right())
    } else if pressed(egui::Key::ArrowUp) {
        (cell.step(face).unwrap_or(cell), face)
    } else if pressed(egui::Key::ArrowDown) {
        (cell.step(face.back()).unwrap_or(cell), face)
    } else {
        return;
    };

    let p = &state.project;
    let open = p
        .levels
        .get(li)
        .and_then(|l| Grid::for_level(p, l))
        .is_some_and(|g| g.is_passable(target));
    if target == cell || open {
        preview.go(li, target, new_face);
    }
}
