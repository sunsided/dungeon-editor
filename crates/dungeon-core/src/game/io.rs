//! The link between the game logic and its driver: the input queue, the tick clock, the
//! published view and the out-going events.
//!
//! The game logic is an `async` function. It waits for a button or for a number of ticks
//! with the futures here; the driver ([`super::Session`]) pushes buttons, advances the
//! clock and polls the logic until it waits again.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use super::view::View;
use super::{Button, Event, Run};

/// The most buttons that the queue holds. Extra presses are dropped.
const MAX_QUEUED: usize = 16;

/// A change to the run that the driver asks for, such as a test poke.
pub type Poke = Box<dyn FnOnce(&mut Run)>;

/// What the logic waits for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Waiting {
    /// The logic runs, or has not started.
    #[default]
    Nothing,
    /// A button press, with no time limit.
    Press,
    /// A button press, or the tick `until`, whichever comes first.
    PressOrTick(u64),
    /// The tick `until`. Presses stay in the queue.
    Tick(u64),
    /// The game is over for good: the logic returned.
    Done,
}

/// The state that the logic and the driver share.
#[derive(Default)]
pub struct Shared {
    /// Buttons pressed and not yet read, oldest first. At most 16.
    pub inputs: VecDeque<Button>,
    /// The clock: ticks since the start, 60 a second.
    pub tick: u64,
    /// What the logic waits for.
    pub waiting: Waiting,
    /// The latest view that the logic published.
    pub view: View,
    /// Events for the driver: sounds, music and saves. The driver drains them.
    pub events: Vec<Event>,
    /// Changes to the run that the logic applies at its next wait.
    pub pokes: Vec<Poke>,
    /// The saved run, if there is one. The logic reads it to continue a game.
    pub save: Option<Run>,
}

impl Shared {
    /// Queue a button press. Drops the press when the queue is full.
    pub fn push(&mut self, button: Button) {
        if self.inputs.len() < MAX_QUEUED {
            self.inputs.push_back(button);
        }
    }
}

/// The handle that the logic uses to reach the shared state.
#[derive(Clone)]
pub struct Io {
    /// The shared state.
    shared: Rc<RefCell<Shared>>,
}

impl Io {
    /// A handle on `shared`.
    #[must_use]
    pub fn new(shared: Rc<RefCell<Shared>>) -> Self {
        Self { shared }
    }

    /// The clock now.
    #[must_use]
    pub fn now(&self) -> u64 {
        self.shared.borrow().tick
    }

    /// Run `f` on the shared state.
    pub fn with<R>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        f(&mut self.shared.borrow_mut())
    }

    /// Send an event to the driver.
    pub fn emit(&self, event: Event) {
        self.with(|s| s.events.push(event));
    }

    /// Drop all queued presses, as the game does before it waits for a fresh one.
    pub fn flush(&self) {
        self.with(|s| s.inputs.clear());
    }

    /// A wait of kind `waiting`: [`Waiting::PressOrTick`] and [`Waiting::Tick`] hold the
    /// tick to wait for.
    #[must_use]
    pub fn wait(&self, waiting: Waiting) -> Wait {
        Wait {
            shared: Rc::clone(&self.shared),
            waiting,
        }
    }
}

/// How a [`Wait`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitEnd {
    /// A button was pressed.
    Press(Button),
    /// The tick came.
    Time,
    /// The driver queued pokes: the logic applies them and waits again.
    Poked,
}

/// A future that ends on a press, on a tick, or on both, as [`Waiting`] says, and on pokes.
pub struct Wait {
    /// The shared state.
    shared: Rc<RefCell<Shared>>,
    /// What to wait for.
    waiting: Waiting,
}

impl Future for Wait {
    type Output = WaitEnd;

    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<WaitEnd> {
        let mut s = self.shared.borrow_mut();
        if !s.pokes.is_empty() {
            s.waiting = Waiting::Nothing;
            return Poll::Ready(WaitEnd::Poked);
        }

        let takes_press = matches!(self.waiting, Waiting::Press | Waiting::PressOrTick(_));
        if takes_press && let Some(b) = s.inputs.pop_front() {
            s.waiting = Waiting::Nothing;
            return Poll::Ready(WaitEnd::Press(b));
        }

        let due = match self.waiting {
            Waiting::PressOrTick(t) | Waiting::Tick(t) => s.tick >= t,
            _ => false,
        };
        if due {
            s.waiting = Waiting::Nothing;
            return Poll::Ready(WaitEnd::Time);
        }

        s.waiting = self.waiting;
        Poll::Pending
    }
}
