//! A frontend helper: real time to ticks, and held movement keys that repeat.

use std::path::Path;

use super::{Button, Prompt, Run, Session};

/// The length of one tick in seconds.
const TICK: f32 = 1.0 / 60.0;

/// The most ticks that one update runs: a long frame does not make the game race.
const MAX_TICKS_PER_UPDATE: u32 = 8;

/// A session plus the keyboard state of a frontend.
pub struct Player {
    /// The game.
    pub session: Session,
    /// The movement buttons held down, oldest first.
    held: Vec<Button>,
    /// Time not yet turned into ticks, in seconds. Below [`TICK`] after each update.
    acc: f32,
}

impl Player {
    /// A player for `session`.
    #[must_use]
    pub fn new(session: Session) -> Self {
        Self {
            session,
            held: Vec::new(),
            acc: 0.0,
        }
    }

    /// A key went down or up. A press goes to the game at once; a held movement key
    /// repeats while the hero walks around.
    pub fn key(&mut self, button: Button, down: bool) {
        if !down {
            self.held.retain(|&b| b != button);
            return;
        }

        if self.held.contains(&button) {
            return;
        }

        if is_movement(button) {
            self.held.push(button);
        }

        self.session.press(button);
    }

    /// Let all keys go, for example when the window loses the focus.
    pub fn release_all(&mut self) {
        self.held.clear();
    }

    /// Advance the game by `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }

        self.acc = (self.acc + dt).min(TICK * 8.0);
        let mut ticks = 0;
        while self.acc >= TICK && ticks < MAX_TICKS_PER_UPDATE {
            self.acc -= TICK;
            ticks += 1;
            self.session.tick();
            self.repeat_held();
        }
    }

    /// Repeat the newest held movement key when the hero waits for the next step.
    fn repeat_held(&mut self) {
        let Some(&b) = self.held.last() else {
            return;
        };

        if self.session.is_idle() && self.session.view().prompt == Prompt::Explore {
            self.session.press(b);
        }
    }
}

/// Whether `b` walks or turns: these repeat while held.
fn is_movement(b: Button) -> bool {
    matches!(
        b,
        Button::Up
            | Button::Down
            | Button::Left
            | Button::Right
            | Button::StrafeLeft
            | Button::StrafeRight
    )
}

/// Read the saved game at `path`. `None` when there is no file or it does not parse.
#[must_use]
pub fn read_save(path: &Path) -> Option<Run> {
    let text = std::fs::read_to_string(path).ok()?;
    novafile::serde::from_str(&text).ok()
}

/// Write `run` as the saved game at `path`: to a temporary file first, then renamed.
///
/// # Errors
///
/// Returns the I/O error when the file cannot be written, or an error of kind `Other` when
/// the run does not serialise.
pub fn write_save(path: &Path, run: &Run) -> std::io::Result<()> {
    let text = novafile::serde::to_string(run).map_err(|e| std::io::Error::other(e.to_string()))?;
    let tmp = path.with_extension("nova.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}
