//! The script interpreter for events and people's talk. A port of the original
//! `script.c`, on the action tree instead of bytecode.

use crate::model::{Cell, Facing};
use crate::script::{Action, Cond};

use super::{Button, Engine, Run};

/// The deepest nesting of `IF` and `ASK` that a script can use. Deeper lists are skipped.
const MAX_NESTING: usize = 64;

/// What the script did that needs a redraw at its end.
#[derive(Debug, Default)]
struct After {
    /// The script used the message box and menu rows: redraw the HUD.
    talked: bool,
    /// Keys, items or gold changed: redraw the inventory.
    inventory: bool,
    /// The hero moved or the map changed: redraw the view.
    view: bool,
}

/// Evaluate `cond` against the run.
fn holds(p: &crate::model::Project, run: &Run, cond: &Cond) -> bool {
    let (base, negated) = cond.base();
    let value = match base {
        Cond::Flag(f) => run.flags.contains(f),
        Cond::Item { id, count } => item_count(p, run, id) >= *count,
        Cond::Keys(n) => run.keys >= *n,
        Cond::Gold(n) => run.stats.gold >= *n,
        Cond::Not(_) => false,
    };

    value != negated
}

/// How many of consumable `id` the hero carries.
fn item_count(p: &crate::model::Project, run: &Run, id: &str) -> u8 {
    p.consumables
        .iter()
        .position(|c| c.id == id)
        .and_then(|i| run.items.get(i))
        .copied()
        .unwrap_or(0)
}

impl<'p> Engine<'p> {
    /// Run the script `actions`. `at` is the cell it belongs to: the event's cell, or where
    /// the person stands.
    pub(super) async fn run_script(&mut self, actions: &'p [Action], at: Cell) {
        let mut stack: Vec<std::slice::Iter<'p, Action>> = vec![actions.iter()];
        let mut after = After::default();

        while let Some(top) = stack.last_mut() {
            let Some(action) = top.next() else {
                stack.pop();
                continue;
            };

            if let Some(branch) = self.step(action, at, &mut after).await
                && stack.len() < MAX_NESTING
            {
                stack.push(branch.iter());
            }
        }

        self.finish_script(&after);
    }

    /// Redraw what the script changed.
    fn finish_script(&mut self, after: &After) {
        if after.talked {
            self.draw_explore_hud();
            self.io.flush();
        } else if after.inventory {
            self.draw_inventory();
        }

        if after.view {
            self.redraw();
        }
    }

    /// Run one action. Returns the branch of an `IF` or `ASK` to run next.
    async fn step(
        &mut self,
        action: &'p Action,
        at: Cell,
        after: &mut After,
    ) -> Option<&'p [Action]> {
        match action {
            Action::Say(text) => {
                self.talk_say(text).await;
                after.talked = true;
            }
            Action::Ask { question, yes, no } => {
                let answer = self.talk_ask(question).await;
                after.talked = true;
                return Some(if answer { yes } else { no });
            }
            Action::If {
                cond,
                then,
                otherwise,
            } => {
                return Some(if holds(self.p, &self.run, cond) {
                    then
                } else {
                    otherwise
                });
            }
            Action::Shop => {
                self.shop().await;
                after.talked = true;
            }
            other => self.step_plain(other, at, after),
        }

        None
    }

    /// Run one action that does not wait for the player.
    fn step_plain(&mut self, action: &Action, at: Cell, after: &mut After) {
        match action {
            Action::Msg(text) => self.message(text),
            Action::Set(f) => {
                self.run.flags.insert(f.clone());
            }
            Action::Clear(f) => {
                self.run.flags.remove(f);
            }
            Action::Heal => {
                self.run.stats.hp = self.run.stats.max_hp;
                self.run.stats.mp = self.run.stats.max_mp;
                self.draw_status();
            }
            Action::Sound(id) => self.sfx(id),
            Action::Win => {
                self.run.won = true;
                self.ending_pending = true;
            }
            Action::Tele { x, y, face } => self.teleport(Cell::new(*x, *y), *face, after),
            Action::Stairs { level, x, y, face } => {
                if let Some(l) = self.p.level_index(level) {
                    self.change_level(l, Cell::new(*x, *y), *face);
                    after.inventory = true;
                    after.view = true;
                }
            }
            Action::Take => {
                if let Some(i) = self.run.object_at(at)
                    && let Some(o) = self.run.objects.get_mut(i)
                {
                    o.gone = true;
                }

                after.view = true;
            }
            Action::Open { x, y } => {
                self.run.open(Cell::new(*x, *y));
                after.view = true;
            }
            other => {
                self.step_goods(other);
                after.inventory = true;
            }
        }
    }

    /// Move the hero on this level.
    fn teleport(&mut self, cell: Cell, face: Facing, after: &mut After) {
        self.run.at = cell;
        self.run.face = face;
        self.run.mark_visited();
        after.view = true;
    }

    /// Give or take items, keys and gold.
    fn step_goods(&mut self, action: &Action) {
        let p = self.p;
        let index = |id: &str| p.consumables.iter().position(|c| c.id == id);
        match action {
            Action::Item { id, count } => {
                if let Some(n) = index(id).and_then(|i| self.run.items.get_mut(i)) {
                    Run::give(n, *count);
                }
            }
            Action::TakeItem { id, count } => {
                if let Some(n) = index(id).and_then(|i| self.run.items.get_mut(i)) {
                    *n = n.saturating_sub(*count);
                }
            }
            Action::Keys(n) => Run::give(&mut self.run.keys, *n),
            Action::Gold(n) => self.run.stats.gold = self.run.stats.gold.saturating_add(*n),
            Action::Pay(n) => self.run.stats.gold = self.run.stats.gold.saturating_sub(*n),
            _ => {}
        }
    }

    /// A line of dialogue: wait for Ok or Back.
    async fn talk_say(&mut self, text: &str) {
        self.message(text);
        self.clear_menu();
        if let Some(r) = self.fld('u') {
            self.panel_row(r.y);
        }

        if let Some(r) = self.fld('w') {
            self.panel_row(r.y);
            self.print(r.x, r.y, "B NEXT");
        }

        self.wait_ok().await;
    }

    /// A yes/no question. Returns whether the answer is yes.
    async fn talk_ask(&mut self, question: &str) -> bool {
        self.message(question);
        self.menu(&["YES", "NO"]).await == Some(0)
    }

    /// A one-row menu: Left and Right choose, Ok picks, Back gives `None`.
    pub(super) async fn menu(&mut self, items: &[&str]) -> Option<usize> {
        let n = items.len();
        if n == 0 {
            return None;
        }

        let mut sel = 0;
        self.io.flush();
        loop {
            self.draw_menu(items, sel);
            self.prompt = super::Prompt::Menu {
                items: items.iter().map(|s| (*s).to_owned()).collect(),
                sel,
            };
            match self.press().await {
                Button::Right | Button::Down => sel = (sel + 1) % n,
                Button::Left | Button::Up => sel = (sel + n - 1) % n,
                Button::Ok | Button::Start => {
                    self.sfx("MENU");
                    return Some(sel);
                }
                Button::Back => return None,
                _ => continue,
            }

            self.sfx("MENU");
        }
    }
}
