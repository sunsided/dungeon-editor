//! The dungeon player: plays a game made with the dungeon editor.
//!
//! `dungeon-player <game.nova | game.json> [--level ID --at X,Y --face N|E|S|W]`
//!
//! Keys: arrows walk and turn, Z or Enter uses and confirms, X or Escape opens the menu and
//! goes back, A and D step sideways, Tab switches the step mode. The game saves next to the
//! project file as `<name>.save.nova`. Music and sounds play on the game-toolkit synth.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{Context as _, bail};
use dungeon_audio::Jukebox;
use dungeon_core::game::{Button, Event, Options, Player, Session, read_save, write_save};
use dungeon_core::model::{Cell, Facing, Project, Start};
use dungeon_core::render::screen::{SCREEN_PX_H, SCREEN_PX_W, compose};
use game_toolkit::prelude::*;
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

fn main() -> Result<()> {
    env_logger::init();
    run::<PlayerApp>(AppConfig {
        title: "Dungeon Player".into(),
        width: u32::try_from(SCREEN_PX_W * 3).unwrap_or(768),
        height: u32::try_from(SCREEN_PX_H * 3).unwrap_or(672),
        ..Default::default()
    })
}

/// The player application.
struct PlayerApp {
    /// The game and its keys.
    player: Player,
    /// The project being played.
    project: Rc<Project>,
    /// Where the saved game lives.
    save_path: PathBuf,
    /// The screen texture, made on the first frame.
    texture: Option<TextureId>,
    /// The screen pixels, reused between frames.
    rgba: Vec<u8>,
    /// The music and sounds.
    jukebox: Jukebox,
}

impl Game for PlayerApp {
    fn init(_ctx: &mut Context) -> Result<Self> {
        let args = Args::parse(std::env::args().skip(1))?;
        let project =
            Rc::new(dungeon_core::io::load_path(&args.project).context("cannot read the game")?);
        let save_path = args.project.with_extension("save.nova");
        let options = Options {
            start: args.start,
            save: read_save(&save_path),
            ..Options::default()
        };
        let session = Session::new(Rc::clone(&project), options)?;

        Ok(Self {
            player: Player::new(session),
            project,
            save_path,
            texture: None,
            rgba: Vec::new(),
            jukebox: Jukebox::default(),
        })
    }

    fn raw_window_event(&mut self, _ctx: &mut Context, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key
                    && let Some(b) = button_of(code)
                {
                    self.player.key(b, event.state == ElementState::Pressed);
                    return true;
                }

                false
            }
            WindowEvent::Focused(false) => {
                self.player.release_all();
                false
            }
            _ => false,
        }
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        self.player.update(dt);
        for event in self.player.session.drain_events() {
            self.jukebox
                .event(ctx.audio.as_mut(), &self.project, &event);
            if let Event::Save(run) = event
                && let Err(e) = write_save(&self.save_path, &run)
            {
                eprintln!("cannot save to {}: {e}", self.save_path.display());
            }
        }

        self.jukebox.update(ctx.audio.as_mut(), &self.project);
        if let Some(e) = self.jukebox.error.take() {
            eprintln!("audio: {e}");
        }
    }

    fn render(&mut self, ctx: &mut Context, frame: &mut Frame) {
        compose(
            &self.project,
            &self.player.session.view(),
            self.player.session.now(),
            &mut self.rgba,
        );
        let (w, h) = (
            u32::try_from(SCREEN_PX_W).unwrap_or(256),
            u32::try_from(SCREEN_PX_H).unwrap_or(224),
        );
        let tex = match self.texture {
            Some(t) => {
                ctx.gfx.update_texture_rgba(t, &self.rgba);
                t
            }
            None => {
                *self.texture.insert(
                    ctx.gfx
                        .create_texture_rgba(w, h, &self.rgba, Some("screen")),
                )
            }
        };

        let (win_w, win_h) = ctx.gfx.size();
        let (pos, size) = fit(win_w, win_h);
        let mut p = frame.painter(&mut ctx.gfx);
        p.clear([0.0, 0.0, 0.0, 1.0]);
        p.sprite(tex, pos, size);
    }
}

/// The largest whole-number scale of the screen that fits the window, centred.
fn fit(win_w: u32, win_h: u32) -> ([f32; 2], [f32; 2]) {
    let (sw, sh) = (
        u32::try_from(SCREEN_PX_W).unwrap_or(256),
        u32::try_from(SCREEN_PX_H).unwrap_or(224),
    );
    let scale = (win_w / sw).min(win_h / sh).max(1);
    let (w, h) = (sw * scale, sh * scale);
    let (x, y) = (win_w.saturating_sub(w) / 2, win_h.saturating_sub(h) / 2);

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "window sizes are below 2^24 pixels: exact in f32"
    )]
    let out = ([x as f32, y as f32], [w as f32, h as f32]);
    out
}

/// The game button of a keyboard key.
fn button_of(code: KeyCode) -> Option<Button> {
    Some(match code {
        KeyCode::ArrowUp | KeyCode::KeyW => Button::Up,
        KeyCode::ArrowDown | KeyCode::KeyS => Button::Down,
        KeyCode::ArrowLeft => Button::Left,
        KeyCode::ArrowRight => Button::Right,
        KeyCode::KeyA => Button::StrafeLeft,
        KeyCode::KeyD => Button::StrafeRight,
        KeyCode::KeyZ | KeyCode::Enter | KeyCode::Space => Button::Ok,
        KeyCode::KeyX | KeyCode::Escape | KeyCode::Backspace => Button::Back,
        KeyCode::Tab => Button::StepMode,
        _ => return None,
    })
}

/// The command line.
struct Args {
    /// The project file.
    project: PathBuf,
    /// Where to start, for "test from here".
    start: Option<Start>,
}

impl Args {
    /// Parse the arguments after the program name.
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let Some(project) = args.next() else {
            bail!(
                "usage: dungeon-player <game.nova | game.json> [--level ID --at X,Y --face N|E|S|W]"
            );
        };

        let (mut level, mut at, mut face) = (None, None, Facing::S);
        while let Some(flag) = args.next() {
            let value = args
                .next()
                .with_context(|| format!("{flag} needs a value"))?;
            match flag.as_str() {
                "--level" => level = Some(value),
                "--at" => at = Some(parse_cell(&value)?),
                "--face" => face = parse_face(&value)?,
                other => bail!("unknown option {other}"),
            }
        }

        let start = level.map(|level| {
            let cell = at.unwrap_or(Cell::new(1, 1));
            Start {
                level,
                x: cell.x,
                y: cell.y,
                face,
            }
        });

        Ok(Self {
            project: Path::new(&project).to_owned(),
            start,
        })
    }
}

/// Parse `X,Y`.
fn parse_cell(s: &str) -> Result<Cell> {
    let (x, y) = s.split_once(',').context("--at needs X,Y")?;
    Ok(Cell::new(x.trim().parse()?, y.trim().parse()?))
}

/// Parse a facing letter.
fn parse_face(s: &str) -> Result<Facing> {
    Ok(match s {
        "N" | "n" => Facing::N,
        "E" | "e" => Facing::E,
        "S" | "s" => Facing::S,
        "W" | "w" => Facing::W,
        _ => bail!("--face needs N, E, S or W"),
    })
}
