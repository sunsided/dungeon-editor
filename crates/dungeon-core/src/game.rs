//! The game: a port of the original engine's exploration, events, battles, menus, title and
//! ending, without any graphics or sound code.
//!
//! The original engine is blocking C: `say()` and `ui_menu()` wait for the pad. Here the
//! logic is an `async` function with the same control flow. It waits on [`io::Io`]; the
//! [`Session`] driver feeds it buttons and ticks and polls it with a no-op waker, on one
//! thread. A frontend draws [`Session::view`] with [`crate::render::screen`] and plays the
//! [`Event`]s.
//!
//! ```mermaid
//! graph LR
//!   driver[Session] -- buttons, ticks --> logic[Engine async logic]
//!   logic -- View --> driver
//!   logic -- Event: sound, music, save --> driver
//!   driver --> frontend[player / editor]
//! ```

mod battle;
mod explore;
mod hud;
pub mod io;
mod menus;
mod play;
mod preview;
mod script;
mod state;
mod title;
pub mod view;

use std::cell::{Ref, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::model::{Cell, Facing, Project, Start};
use crate::render::Camera;
use crate::screens::{Layout, LayoutError};

pub use play::{Player, read_save, write_save};
pub use preview::preview;
pub use state::{Counters, LevelState, Obj, Run, Stats};
pub use view::{Lineup, Mini, Motion, Overlay, Pose, Prompt, Tile, TileMap, View};

use io::{Io, Shared, WaitEnd, Waiting};

/// A button of the game pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// Up: walk forward.
    Up,
    /// Down: walk back.
    Down,
    /// Left: turn left, or the menu entry to the left.
    Left,
    /// Right: turn right, or the menu entry to the right.
    Right,
    /// Use what is ahead, or confirm. Button B of the original game.
    Ok,
    /// Open the pause menu, or go back. Button C of the original game.
    Back,
    /// Step left without a turn.
    StrafeLeft,
    /// Step right without a turn.
    StrafeRight,
    /// Start: leave the title screen.
    Start,
    /// Switch between smooth and quick steps.
    StepMode,
}

impl Button {
    /// A small number for each button, mixed into the random generator.
    fn code(self) -> u8 {
        match self {
            Self::Up => 1,
            Self::Down => 2,
            Self::Left => 4,
            Self::Right => 8,
            Self::Ok => 16,
            Self::Back => 32,
            Self::StrafeLeft => 64,
            Self::StrafeRight => 128,
            Self::Start => 3,
            Self::StepMode => 5,
        }
    }

    /// Whether the button confirms or goes back: the buttons that end a message.
    #[must_use]
    pub fn is_ok_or_back(self) -> bool {
        matches!(self, Self::Ok | Self::Back | Self::Start)
    }
}

/// Something the frontend must do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Play the sound with this id.
    Sound(String),
    /// Play the song with this id, looping. An empty id stops the music.
    Music(String),
    /// Play the song `song` once, then the song `then`.
    Jingle {
        /// The jingle.
        song: String,
        /// The song after the jingle.
        then: String,
    },
    /// Store this run as the saved game.
    Save(Box<Run>),
    /// The hero won: the ending ran.
    Won,
}

/// How a session starts and plays.
#[derive(Debug, Clone)]
pub struct Options {
    /// Start here and skip the title: "test from here". `None` plays the whole game.
    pub start: Option<Start>,
    /// The saved game, if there is one.
    pub save: Option<Run>,
    /// Monsters move. Tests turn this off for a fixed route.
    pub ai: bool,
    /// How long a battle message stays, in ticks, when no button skips it.
    pub say_ticks: u64,
    /// The seed of the random generator.
    pub seed: u8,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            start: None,
            save: None,
            ai: true,
            say_ticks: 70,
            seed: 0x5A,
        }
    }
}

/// An error that stops a game from starting.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The game has no levels.
    #[error("the game has no levels")]
    NoLevels,
    /// The screen layouts have problems.
    #[error("the screen layouts have {} problem(s)", .0.len())]
    Layout(Vec<LayoutError>),
}

/// The logic as a boxed future, polled by [`Session`].
type Logic = Pin<Box<dyn Future<Output = ()>>>;

/// A running game: the logic, its input queue and its published view.
pub struct Session {
    /// The state the driver and the logic share.
    shared: Rc<RefCell<Shared>>,
    /// The logic. `None` after it returned.
    logic: Option<Logic>,
}

impl Session {
    /// Start a game of `project`.
    ///
    /// # Errors
    ///
    /// Returns [`StartError`] when the game has no levels or the screen layouts do not parse.
    pub fn new(project: Rc<Project>, options: Options) -> Result<Self, StartError> {
        if project.levels.is_empty() {
            return Err(StartError::NoLevels);
        }

        let layout = Layout::parse(&project.screens).map_err(StartError::Layout)?;
        let save = options.save.clone().filter(|run| run.fits(&project));
        let shared = Rc::new(RefCell::new(Shared {
            save,
            ..Shared::default()
        }));
        let io = Io::new(Rc::clone(&shared));
        let logic: Logic = Box::pin(async move {
            let p = project;
            let mut engine = Engine::new(&p, layout, io, options);
            engine.main().await;
        });

        let mut session = Self {
            shared,
            logic: Some(logic),
        };
        session.poll();
        Ok(session)
    }

    /// Press a button.
    pub fn press(&mut self, button: Button) {
        self.shared.borrow_mut().push(button);
        self.poll();
    }

    /// Advance the clock by one tick (1/60 s).
    pub fn tick(&mut self) {
        {
            let mut s = self.shared.borrow_mut();
            s.tick = s.tick.saturating_add(1);
        }

        self.poll();
    }

    /// The clock: ticks since the start.
    #[must_use]
    pub fn now(&self) -> u64 {
        self.shared.borrow().tick
    }

    /// What the logic waits for.
    #[must_use]
    pub fn waiting(&self) -> Waiting {
        self.shared.borrow().waiting
    }

    /// Whether the logic waits for a press and no press is queued: a held button may
    /// repeat now.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        let s = self.shared.borrow();
        s.inputs.is_empty() && matches!(s.waiting, Waiting::Press | Waiting::PressOrTick(_))
    }

    /// The view that the logic published last.
    #[must_use]
    pub fn view(&self) -> Ref<'_, View> {
        Ref::map(self.shared.borrow(), |s| &s.view)
    }

    /// Take the events that the logic sent since the last call.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.shared.borrow_mut().events)
    }

    /// Change the run at the logic's next wait, then let the logic run.
    pub fn poke(&mut self, f: impl FnOnce(&mut Run) + 'static) {
        self.shared.borrow_mut().pokes.push(Box::new(f));
        self.poll();
    }

    /// Poll the logic until it waits.
    ///
    /// One poll is enough: the logic waits only on the shared state, and nothing changes it
    /// between the poll and the return.
    fn poll(&mut self) {
        let Some(logic) = self.logic.as_mut() else {
            return;
        };

        let mut cx = Context::from_waker(Waker::noop());
        if let Poll::Ready(()) = logic.as_mut().poll(&mut cx) {
            self.logic = None;
            self.shared.borrow_mut().waiting = Waiting::Done;
        }
    }
}

/// The ticks of one step or turn: smooth, then quick.
const MOVE_TICKS: [u64; 2] = [12, 6];

/// The game logic: the port of the original engine's globals and functions.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the independent flags of the original engine: a state enum would mix them"
)]
struct Engine<'p> {
    /// The game.
    p: &'p Project,
    /// The screen layouts.
    layout: Layout,
    /// The link to the driver.
    io: Io,
    /// The options of the session.
    opts: Options,
    /// The state of the game.
    run: Run,
    /// The HUD tiles.
    hud: TileMap,
    /// The name of the screen last drawn.
    screen: &'static str,
    /// A message is on screen.
    msg_shown: bool,
    /// The camera of the view.
    motion: Motion,
    /// The id of the view palette.
    palette: String,
    /// The battle lineup.
    lineup: Option<Lineup>,
    /// The overlay of the title and ending.
    overlay: Option<Overlay>,
    /// What the logic waits for, published with the view.
    prompt: Prompt,
    /// The automap is open.
    map_open: bool,
    /// The hero died: the next Ok continues or restarts.
    dead: bool,
    /// The object index of the monster group to fight next.
    battle_pending: Option<usize>,
    /// The ending starts at the next quiet moment.
    ending_pending: bool,
}

impl<'p> Engine<'p> {
    /// A new engine. The game starts in [`Engine::main`].
    fn new(p: &'p Project, layout: Layout, io: Io, opts: Options) -> Self {
        let start = opts.start.clone().unwrap_or_else(|| p.start.clone());
        Self {
            p,
            layout,
            io,
            run: Run::new(p, &start, opts.seed),
            opts,
            hud: TileMap::default(),
            screen: "explore",
            msg_shown: false,
            motion: Motion::still(Camera::at(start.x, start.y, start.face)),
            palette: String::new(),
            lineup: None,
            overlay: None,
            prompt: Prompt::Busy,
            map_open: false,
            dead: false,
            battle_pending: None,
            ending_pending: false,
        }
    }

    /// The whole game: title and start menu, or "test from here", then exploration.
    async fn main(&mut self) {
        self.draw_static_hud();
        if let Some(start) = self.opts.start.clone() {
            self.new_game(&start);
        } else {
            self.start_menu().await;
        }

        self.explore().await;
    }

    /// Publish the view and apply pending pokes. Called before every wait.
    fn publish(&mut self) {
        let pokes = self.io.with(|s| std::mem::take(&mut s.pokes));
        for poke in pokes {
            poke(&mut self.run);
        }

        let view = View {
            hud: self.hud.clone(),
            motion: self.motion,
            palette: self.palette.clone(),
            lineup: self.lineup.clone(),
            automap: self.map_open,
            overlay: self.overlay,
            run: Some(self.run.clone()),
            prompt: self.prompt.clone(),
        };
        self.io.with(|s| s.view = view);
    }

    /// Publish, then wait as `waiting` says. Pokes that arrive while waiting are applied
    /// and published at once; the wait then goes on. Gives the press, or `None` at the time.
    async fn wait(&mut self, waiting: Waiting) -> Option<Button> {
        loop {
            self.publish();
            let wait = self.io.wait(waiting);
            match wait.await {
                WaitEnd::Press(b) => {
                    self.run.stir(b.code());
                    return Some(b);
                }
                WaitEnd::Time => return None,
                WaitEnd::Poked => {}
            }
        }
    }

    /// Wait for a button press.
    async fn press(&mut self) -> Button {
        self.wait(Waiting::Press).await.unwrap_or(Button::Ok)
    }

    /// Wait for a press, or `ticks` ticks.
    async fn press_or(&mut self, ticks: u64) -> Option<Button> {
        let until = self.io.now().saturating_add(ticks);
        self.wait(Waiting::PressOrTick(until)).await
    }

    /// Wait for `ticks` ticks; presses stay queued.
    async fn sleep(&mut self, ticks: u64) {
        self.prompt = Prompt::Busy;
        let until = self.io.now().saturating_add(ticks);
        self.wait(Waiting::Tick(until)).await;
    }

    /// Wait for Ok or Back. Other presses are dropped.
    async fn wait_ok(&mut self) {
        self.prompt = Prompt::Wait;
        self.io.flush();
        while !self.press().await.is_ok_or_back() {}
    }

    /// Show `text` and pause for the say time; Ok or Back skips the rest.
    async fn say(&mut self, text: &str) {
        self.message(text);
        self.prompt = Prompt::Say;
        self.io.flush();
        let until = self.io.now().saturating_add(self.opts.say_ticks);
        loop {
            let left = until.saturating_sub(self.io.now());
            match self.press_or(left).await {
                Some(b) if b.is_ok_or_back() => return,
                Some(_) => {}
                None => return,
            }
        }
    }

    /// Play the sound `id`.
    fn sfx(&self, id: &str) {
        self.io.emit(Event::Sound(id.to_owned()));
    }

    /// Play the song `id`.
    fn music(&self, id: &str) {
        self.io.emit(Event::Music(id.to_owned()));
    }

    /// The ticks of one step or turn in the current step mode.
    fn move_ticks(&self) -> u64 {
        MOVE_TICKS[usize::from(self.run.quick)]
    }

    /// Move the camera to `to` over `ticks` ticks and wait until it arrives.
    async fn animate(&mut self, to: Camera, ticks: u64) {
        let now = self.io.now();
        self.motion = Motion {
            from: self.motion.at(now),
            to,
            start: now,
            ticks,
        };
        self.sleep(ticks).await;
    }

    /// Put the camera at the hero's cell at once.
    fn redraw(&mut self) {
        self.motion = Motion::still(Camera::at(self.run.at.x, self.run.at.y, self.run.face));
    }

    /// The camera of the hero on `cell` facing `face`.
    fn camera(cell: Cell, face: Facing) -> Camera {
        Camera::at(cell.x, cell.y, face)
    }
}
