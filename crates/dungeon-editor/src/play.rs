//! The test window: the game, run inside the editor on a copy of the project.

use std::rc::Rc;
use std::time::Instant;

use dungeon_audio::Jukebox;
use dungeon_core::game::{Button, Options, Player, Session};
use dungeon_core::model::{Project, Start};
use dungeon_core::render::screen::{SCREEN_PX_H, SCREEN_PX_W, compose};
use game_toolkit::prelude::{Audio, egui};

/// The scale of the game screen in the window.
const SCALE: f32 = 2.0;

/// The test window and its game.
#[derive(Default)]
pub struct PlayWindow {
    /// The window is open.
    open: bool,
    /// The game, if it started.
    player: Option<Player>,
    /// The copy of the project that the game plays.
    project: Option<Rc<Project>>,
    /// The texture of the game screen.
    texture: Option<egui::TextureHandle>,
    /// The screen pixels, reused between frames.
    rgba: Vec<u8>,
    /// Why the game did not start.
    error: Option<String>,
    /// The time of the last update.
    last: Option<Instant>,
    /// The music and sounds of the game.
    jukebox: Jukebox,
}

impl PlayWindow {
    /// Start a game of a copy of `project`: from `start`, or from the title when `None`.
    pub fn start(&mut self, project: &Project, start: Option<Start>) {
        let project = Rc::new(project.clone());
        let options = Options {
            start,
            ..Options::default()
        };

        self.open = true;
        self.last = None;
        self.jukebox.stop();
        match Session::new(Rc::clone(&project), options) {
            Ok(session) => {
                self.player = Some(Player::new(session));
                self.project = Some(project);
                self.error = None;
            }
            Err(e) => {
                self.player = None;
                self.error = Some(e.to_string());
            }
        }
    }

    /// Draw the window, if it is open, and run the game.
    pub fn show(&mut self, ctx: &egui::Context, audio: Option<&mut Audio>) {
        if !self.open {
            return;
        }

        let mut open = self.open;
        egui::Window::new("Test play")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| self.body(ui, audio));
        self.open = open;

        if !self.open {
            self.player = None;
            self.texture = None;
            self.jukebox.stop();
        }
    }

    /// The game screen and the key help.
    fn body(&mut self, ui: &mut egui::Ui, mut audio: Option<&mut Audio>) {
        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::RED, format!("The game cannot start: {e}"));
            return;
        }

        let (Some(player), Some(project)) = (self.player.as_mut(), self.project.as_ref()) else {
            return;
        };

        let now = Instant::now();
        let dt = self
            .last
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        self.last = Some(now);

        feed_keys(ui.ctx(), player);
        player.update(dt);
        for event in player.session.drain_events() {
            self.jukebox.event(audio.as_deref_mut(), project, &event);
        }

        self.jukebox.update(audio, project);

        compose(
            project,
            &player.session.view(),
            player.session.now(),
            &mut self.rgba,
        );
        let image =
            egui::ColorImage::from_rgba_unmultiplied([SCREEN_PX_W, SCREEN_PX_H], &self.rgba);
        let texture = match &mut self.texture {
            Some(t) => {
                t.set(image, egui::TextureOptions::NEAREST);
                t.clone()
            }
            None => self
                .texture
                .insert(
                    ui.ctx()
                        .load_texture("test-play", image, egui::TextureOptions::NEAREST),
                )
                .clone(),
        };

        #[expect(
            clippy::cast_precision_loss,
            clippy::as_conversions,
            reason = "the screen is 256 by 224 pixels: exact in f32"
        )]
        let size = egui::vec2(SCREEN_PX_W as f32, SCREEN_PX_H as f32) * SCALE;
        ui.add(egui::Image::new(&texture).fit_to_exact_size(size));
        ui.label(
            egui::RichText::new(
                "Arrows walk · Z use/OK · X menu/back · A/D strafe · Tab step mode",
            )
            .weak(),
        );
        ui.ctx().request_repaint();
    }
}

/// Pass the game keys of this frame to `player`, unless a text field has the keyboard.
fn feed_keys(ctx: &egui::Context, player: &mut Player) {
    if !ctx.egui_wants_keyboard_input() {
        let keys: Vec<(Button, bool)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed,
                        repeat: false,
                        ..
                    } => button_of(*key).map(|b| (b, *pressed)),
                    _ => None,
                })
                .collect()
        });
        for (b, down) in keys {
            player.key(b, down);
        }
    }
}

/// The game button of an editor key.
fn button_of(key: egui::Key) -> Option<Button> {
    Some(match key {
        egui::Key::ArrowUp | egui::Key::W => Button::Up,
        egui::Key::ArrowDown | egui::Key::S => Button::Down,
        egui::Key::ArrowLeft => Button::Left,
        egui::Key::ArrowRight => Button::Right,
        egui::Key::A => Button::StrafeLeft,
        egui::Key::D => Button::StrafeRight,
        egui::Key::Z | egui::Key::Enter | egui::Key::Space => Button::Ok,
        egui::Key::X | egui::Key::Escape | egui::Key::Backspace => Button::Back,
        egui::Key::Tab => Button::StepMode,
        _ => return None,
    })
}
