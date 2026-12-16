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

    /// Wait for a button press.
    #[must_use]
    pub fn press(&self) -> Wait {
        self.wait(Waiting::Press)
    }

    /// Wait for a button press or for `ticks` ticks. Gives `None` when the time runs out.
    #[must_use]
    pub fn press_or(&self, ticks: u64) -> Wait {
        let until = self.now().saturating_add(ticks);
        self.wait(Waiting::PressOrTick(until))
    }

    /// Wait for `ticks` ticks. Presses stay queued for later.
    #[must_use]
    pub fn sleep(&self, ticks: u64) -> Wait {
        let until = self.now().saturating_add(ticks);
        self.wait(Waiting::Tick(until))
    }

    /// Drop all queued presses, as the game does before it waits for a fresh one.
    pub fn flush(&self) {
        self.with(|s| s.inputs.clear());
    }

    /// A wait of kind `waiting`.
    fn wait(&self, waiting: Waiting) -> Wait {
        Wait {
            shared: Rc::clone(&self.shared),
            waiting,
        }
    }
}

/// A future that ends on a press, on a tick, or on both, as [`Waiting`] says.
pub struct Wait {
    /// The shared state.
    shared: Rc<RefCell<Shared>>,
    /// What to wait for.
    waiting: Waiting,
}

impl Future for Wait {
    type Output = Option<Button>;

    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Button>> {
        let mut s = self.shared.borrow_mut();
        let takes_press = matches!(self.waiting, Waiting::Press | Waiting::PressOrTick(_));
        if takes_press && let Some(b) = s.inputs.pop_front() {
            s.waiting = Waiting::Nothing;
            return Poll::Ready(Some(b));
        }

        let due = match self.waiting {
            Waiting::PressOrTick(t) | Waiting::Tick(t) => s.tick >= t,
            _ => false,
        };
        if due {
            s.waiting = Waiting::Nothing;
            return Poll::Ready(None);
        }

        s.waiting = self.waiting;
        Poll::Pending
    }
}
