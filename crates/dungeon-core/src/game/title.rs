//! The title screen, the start menu and the ending. A port of the original `game.c` title
//! and ending code.

use crate::model::{Facing, TitleMode};

use super::{Button, Engine, Event, Overlay};

/// The ticks of one quarter turn of the title view.
const TITLE_TURN_TICKS: u64 = 90;

impl Engine<'_> {
    /// The title, then CONTINUE or NEW GAME when a save exists.
    pub(super) async fn start_menu(&mut self) {
        let start = self.p.start.clone();
        self.new_game(&start);
        self.title_screen().await;
        self.enter_level();
        self.draw_explore_hud();
        self.redraw();

        if self.has_save() {
            self.message("A SAVED ADVENTURE WAS|FOUND");
            if self.menu(&["CONTINUE", "NEW GAME"]).await == Some(0) && self.load_game() {
                return;
            }

            self.draw_explore_hud();
        }

        self.message(&self.p.text.intro.clone());
    }

    /// The title screen, until Ok or Start.
    async fn title_screen(&mut self) {
        let title = &self.p.title;
        self.music(&self.p.music.title);
        self.draw_title();
        self.io.flush();
        if title.mode == TitleMode::Picture {
            self.prompt = super::Prompt::Title;
            while !self.press().await.is_ok_or_back() {}
        } else {
            self.title_turn().await;
        }

        self.overlay = None;
        self.sfx("PICKUP");
    }

    /// The title view turns slowly around the title cell until Ok or Start.
    async fn title_turn(&mut self) {
        let at = self.p.title.at;
        let mut face = Facing::E;
        self.motion = super::Motion::still(Self::camera(at, face));
        loop {
            face = face.right();
            let now = self.io.now();
            self.motion = super::Motion {
                from: self.motion.at(now),
                to: Self::camera(at, face),
                start: now,
                ticks: TITLE_TURN_TICKS,
            };

            self.prompt = super::Prompt::Title;
            if self
                .press_or(TITLE_TURN_TICKS)
                .await
                .is_some_and(Button::is_ok_or_back)
            {
                return;
            }
        }
    }

    /// One page of the ending: shown three times as long as a battle message.
    async fn ending_say(&mut self, text: &str) {
        self.message(text);
        self.prompt = super::Prompt::Say;
        self.io.flush();
        let until = self
            .io
            .now()
            .saturating_add(self.opts.say_ticks.saturating_mul(3));
        loop {
            let left = until.saturating_sub(self.io.now());
            match self.press_or(left).await {
                Some(b) if b.is_ok_or_back() => return,
                Some(_) => {}
                None => return,
            }
        }
    }

    /// The ending: three pages, the numbers, a last look back, then the title again.
    pub(super) async fn ending(&mut self) {
        self.ending_pending = false;
        self.music(&self.p.music.ending.clone());
        let pages = self.p.text.ending.clone();
        let page = |i: usize| pages.get(i).cloned().unwrap_or_default();

        self.ending_say(&page(0)).await;
        self.ending_say(&page(1)).await;
        self.draw_ending_screen();
        self.ending_say(&page(2)).await;

        self.motion = super::Motion::still(Self::camera(self.run.at, self.run.face.back()));
        self.overlay = Some(Overlay::TheEnd);
        self.message("PRESS B TO RETURN|TO THE TITLE");
        self.prompt = super::Prompt::Wait;
        self.io.flush();
        while self.press().await != Button::Ok {}

        self.overlay = None;
        self.io.emit(Event::Won);
        self.start_menu().await;
    }
}

impl Engine<'_> {
    /// Draw the title screen: its layout, palette and overlay, and the view at the title
    /// cell, facing east.
    pub(super) fn draw_title(&mut self) {
        let title = &self.p.title;
        self.draw_screen("title");
        self.palette.clone_from(&title.palette);
        self.overlay = Some(match title.mode {
            TitleMode::Logo => Overlay::Logo,
            TitleMode::Image => Overlay::Image,
            TitleMode::Picture => Overlay::Picture,
        });
        self.motion = super::Motion::still(Self::camera(title.at, Facing::E));
    }

    /// Draw the ending screen with the hero level, the foes, the gold and the steps.
    pub(super) fn draw_ending_screen(&mut self) {
        self.draw_screen("ending");
        self.field_num('l', u16::from(self.run.stats.level), 2);
        self.field_num('f', self.run.counters.kills.min(999), 3);
        self.field_num('g', self.run.stats.gold.min(9999), 4);
        self.field_num('t', self.run.counters.moves, 5);
    }
}
