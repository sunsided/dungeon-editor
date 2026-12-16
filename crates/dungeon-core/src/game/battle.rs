//! Turn-based battles against a group of one to three monsters of one kind. A port of the
//! original `battle.c`.

use crate::model::{KindRef, Monster, SpellArmor};

use super::{Button, Engine, Lineup, Pose};

/// The main battle menu.
const MAIN_MENU: [&str; 4] = ["FIGHT", "MAGIC", "ITEM", "RUN"];

/// How a battle ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// All enemies fell.
    Won,
    /// The hero ran away.
    Ran,
    /// The hero fell.
    Lost,
}

/// The state of one battle.
struct Fight<'p> {
    /// The monster kind.
    m: &'p Monster,
    /// The object index of the group.
    obj: usize,
    /// The hit points of each enemy; 0 means fallen.
    hp: Vec<u8>,
    /// The round, from 1.
    round: u8,
}

impl Fight<'_> {
    /// The number of enemies that still stand.
    fn alive(&self) -> usize {
        self.hp.iter().filter(|&&h| h > 0).count()
    }
}

/// The damage of an attack: `atk` plus up to half of it, less `def`; at least 1.
fn roll(rnd: u8, atk: u8, def: u8) -> u8 {
    let d = atk.saturating_add(rnd % (atk / 2 + 1));
    if d > def { d - def } else { 1 }
}

impl<'p> Engine<'p> {
    /// Fight the monster group of object `obj`. Returns when the battle is over.
    pub(super) async fn battle(&mut self, obj: usize) {
        let Some(KindRef::Monster(m)) = self.kind_of(obj) else {
            return;
        };
        let n = self.run.objects.get(obj).map_or(1, |o| o.n.clamp(1, 3));
        let mut fight = Fight {
            m,
            obj,
            hp: vec![m.hp.max(1); usize::from(n)],
            round: 0,
        };

        self.music(if m.boss {
            &self.p.music.boss
        } else {
            &self.p.music.battle
        });
        self.draw_screen("battle");
        self.draw_status();
        self.lineup = Some(Lineup {
            kind: m.id.clone(),
            foes: vec![Some(Pose::Idle); usize::from(n)],
            arrow: None,
        });
        self.draw_group(&fight);
        let intro = if n > 1 {
            format!("{} {} {}!", m.group, n, m.plural)
        } else {
            format!("A {} APPEARS!", m.name)
        };
        self.say(&intro).await;

        let outcome = self.battle_rounds(&mut fight).await;
        self.end_battle(&fight, outcome).await;
    }

    /// The rounds of a battle, until it ends.
    async fn battle_rounds(&mut self, fight: &mut Fight<'p>) -> Outcome {
        loop {
            fight.round = fight.round.wrapping_add(1);
            if self.player_turn(fight).await {
                return Outcome::Ran;
            }

            if fight.alive() == 0 {
                return Outcome::Won;
            }

            self.clear_menu();
            self.enemies_turn(fight).await;
            if self.run.stats.hp == 0 {
                return Outcome::Lost;
            }
        }
    }

    /// What happens after the battle.
    async fn end_battle(&mut self, fight: &Fight<'p>, outcome: Outcome) {
        let level_song = self.level().map(|l| l.music.clone()).unwrap_or_default();
        match outcome {
            Outcome::Ran => {
                if let Some(o) = self.run.objects.get_mut(fight.obj) {
                    o.stun = 4;
                }

                self.music(&level_song);
            }
            Outcome::Won => {
                if let Some(o) = self.run.objects.get_mut(fight.obj) {
                    o.gone = true;
                }

                self.io.emit(super::Event::Jingle {
                    song: self.p.music.victory.clone(),
                    then: level_song,
                });
                self.victory(fight).await;
            }
            Outcome::Lost => {
                self.dead = true;
                self.music(&self.p.music.gameover.clone());
                self.sfx("HURT");
                self.message("YOU HAVE FALLEN...|PRESS B TO TRY AGAIN");
            }
        }

        self.lineup = None;
    }

    /// The enemy group name on the battle screen.
    fn draw_group(&mut self, fight: &Fight<'_>) {
        let alive = fight.alive();
        let name = if alive > 1 {
            format!("{} X{alive}", fight.m.name)
        } else {
            fight.m.name.clone()
        };
        if let Some(r) = self.fld('e') {
            self.clear_row(r.y);
        }

        self.field_text('e', &name);
    }

    /// Set the pose of enemy `t`.
    fn pose(&mut self, t: usize, pose: Option<Pose>) {
        if let Some(f) = self.lineup.as_mut().and_then(|l| l.foes.get_mut(t)) {
            *f = pose;
        }
    }

    /// The hero's turn. Returns whether the hero ran away.
    async fn player_turn(&mut self, fight: &mut Fight<'p>) -> bool {
        loop {
            let choice = self.menu(&MAIN_MENU).await;
            if choice != Some(1) {
                self.clear_menu();
            }

            let done = match choice {
                Some(0) => self.fight_action(fight).await,
                Some(1) => self.magic_action(fight).await,
                Some(2) => self.use_item_menu().await,
                Some(3) => return self.run_action(fight).await,
                _ => false,
            };
            if done {
                return false;
            }
        }
    }

    /// FIGHT: pick a target and strike. Returns whether the turn is used.
    async fn fight_action(&mut self, fight: &mut Fight<'p>) -> bool {
        let Some(t) = self.pick_target(fight).await else {
            return false;
        };

        self.clear_menu();
        self.sfx("HIT");
        if self.run.rnd() & 15 == 1 {
            self.say("YOU SWING AND MISS!").await;
            return true;
        }

        let r = self.run.rnd();
        let mut d = roll(r, self.eff_atk(), fight.m.df);
        if self.run.rnd().trailing_zeros() >= 4 {
            d = d.saturating_mul(2);
            self.say("A CRITICAL HIT!").await;
        }

        self.hurt_enemy(fight, t, d, "YOU HIT THE ").await;
        true
    }

    /// MAGIC: heal or fire. Returns whether the turn is used.
    async fn magic_action(&mut self, fight: &mut Fight<'p>) -> bool {
        let heal = self.p.player.heal.clone();
        let fire = self.p.player.fire.clone();
        let (heal_label, fire_label) =
            (format!("HEAL {}MP", heal.mp), format!("FIRE {}MP", fire.mp));
        let choice = self
            .menu(&[heal_label.as_str(), fire_label.as_str(), "BACK"])
            .await;
        self.clear_menu();
        match choice {
            Some(0) => {
                if self.run.stats.mp < heal.mp {
                    self.say("NOT ENOUGH MP!").await;
                    return false;
                }

                let s = &mut self.run.stats;
                s.mp -= heal.mp;
                let d = heal
                    .base
                    .saturating_add(s.level.saturating_mul(heal.per_level));
                s.hp = s.hp.saturating_add(d).min(s.max_hp);
                self.sfx("MAGIC");
                self.draw_status();
                self.say("A WARM LIGHT HEALS YOU").await;
                true
            }
            Some(1) => self.cast_fire(fight).await,
            _ => false,
        }
    }

    /// FIRE: pick a target and burn it. Returns whether the turn is used.
    async fn cast_fire(&mut self, fight: &mut Fight<'p>) -> bool {
        let fire = self.p.player.fire.clone();
        if self.run.stats.mp < fire.mp {
            self.say("NOT ENOUGH MP!").await;
            return false;
        }

        let Some(t) = self.pick_target(fight).await else {
            return false;
        };

        self.clear_menu();
        self.run.stats.mp -= fire.mp;
        self.draw_status();
        self.sfx("MAGIC");
        let extra = self.run.rnd() & 3;
        let mut d = fire
            .base
            .saturating_add(self.run.stats.level.saturating_mul(fire.per_level))
            .saturating_add(extra);
        if fight.m.fire_weak {
            d = d.saturating_mul(2);
            self.say("THE FLAMES SEAR IT!").await;
        }

        self.hurt_enemy(fight, t, d, "FIRE BURNS THE ").await;
        true
    }

    /// RUN: try to flee. Returns whether the hero got away.
    async fn run_action(&mut self, fight: &Fight<'p>) -> bool {
        if fight.m.run == 0 {
            self.say("THERE IS NO ESCAPE!").await;
            return false;
        }

        if self.run.rnd() % 100 < fight.m.run {
            self.say("YOU GOT AWAY!").await;
            return true;
        }

        self.say("YOU CAN'T ESCAPE!").await;
        false
    }

    /// Pick a standing enemy with the arrow. `None` means back.
    async fn pick_target(&mut self, fight: &Fight<'p>) -> Option<usize> {
        let standing: Vec<usize> = (0..fight.hp.len()).filter(|&i| fight.hp[i] > 0).collect();
        let [mut t, ..] = standing[..] else {
            return None;
        };
        if standing.len() == 1 {
            return Some(t);
        }

        if let Some(r) = self.fld('w') {
            self.panel_row(r.y);
        }

        if let Some(r) = self.fld('u') {
            self.panel_row(r.y);
            self.print(r.x + 2, r.y, "WHICH ONE?");
        }

        let picked = loop {
            self.set_arrow(Some(t));
            self.prompt = super::Prompt::Target;
            match self.press().await {
                Button::Ok => break Some(t),
                Button::Back => break None,
                Button::Right => t = Self::next_standing(&standing, t, 1),
                Button::Left => t = Self::next_standing(&standing, t, standing.len() - 1),
                _ => continue,
            }

            self.sfx("MENU");
        };

        self.set_arrow(None);
        picked
    }

    /// The standing enemy `by` places after `t` in `standing`, round the end.
    fn next_standing(standing: &[usize], t: usize, by: usize) -> usize {
        let pos = standing.iter().position(|&s| s == t).unwrap_or(0);
        standing
            .get((pos + by) % standing.len())
            .copied()
            .unwrap_or(t)
    }

    /// Show the target arrow over enemy `t`, or hide it.
    fn set_arrow(&mut self, t: Option<usize>) {
        if let Some(l) = self.lineup.as_mut() {
            l.arrow = t;
        }
    }

    /// Hurt enemy `t` by `dmg`, with a flash and a message.
    async fn hurt_enemy(&mut self, fight: &mut Fight<'p>, t: usize, dmg: u8, verb: &str) {
        let Some(hp) = fight.hp.get_mut(t) else {
            return;
        };

        *hp = hp.saturating_sub(dmg);
        let fell = *hp == 0;
        self.pose(t, Some(Pose::Flash));
        self.say(&format!("{verb}{} FOR {dmg}!", fight.m.name))
            .await;
        self.pose(t, Some(Pose::Idle));
        if fell {
            self.pose(t, None);
            self.say(&format!("THE {}{}", fight.m.name, fight.m.death))
                .await;
            self.run.counters.kills = self.run.counters.kills.saturating_add(1);
            self.draw_group(fight);
        }
    }

    /// The enemies' turn: each standing enemy attacks or casts its spell.
    async fn enemies_turn(&mut self, fight: &Fight<'p>) {
        for i in 0..fight.hp.len() {
            if self.run.stats.hp == 0 {
                return;
            }

            if fight.hp[i] == 0 {
                continue;
            }

            self.pose(i, Some(Pose::Strike));
            self.sleep(8).await;
            self.pose(i, Some(Pose::Idle));
            self.enemy_attack(fight).await;
        }
    }

    /// One enemy attack: its spell on spell rounds, otherwise a blow or a miss.
    async fn enemy_attack(&mut self, fight: &Fight<'p>) {
        let m = fight.m;
        if let Some(spell) = m
            .spell
            .as_ref()
            .filter(|s| s.every > 0 && fight.round.is_multiple_of(s.every))
        {
            let armor = match spell.armor {
                SpellArmor::Full => self.eff_def(),
                SpellArmor::Half => self.eff_def() / 2,
                SpellArmor::None => 0,
            };
            let r = self.run.rnd() % spell.rnd.max(1);
            let d = spell.dmg.saturating_add(r);
            let d = if d > armor { d - armor } else { 1 };
            self.hurt_hero(d, "MAGIC");
            self.say(&format!("THE {} {} {d} DAMAGE!", m.name, spell.text))
                .await;
            return;
        }

        if self.run.rnd().trailing_zeros() >= 3 {
            self.say(&format!("THE {} MISSES", m.name)).await;
            return;
        }

        let r = self.run.rnd();
        let d = roll(r, m.atk, self.eff_def());
        self.hurt_hero(d, "HURT");
        self.say(&format!("THE {} HITS YOU|FOR {d} DAMAGE", m.name))
            .await;
    }

    /// The hero loses `d` hit points, with sound `sound`.
    fn hurt_hero(&mut self, d: u8, sound: &str) {
        let s = &mut self.run.stats;
        s.hp = s.hp.saturating_sub(d);
        self.run.counters.hits_taken = self.run.counters.hits_taken.saturating_add(1);
        self.sfx(sound);
        self.draw_status();
    }

    /// The reward: experience, gold, level ups and maybe loot.
    async fn victory(&mut self, fight: &Fight<'p>) {
        let n = u16::try_from(fight.hp.len()).unwrap_or(1);
        let (gx, gg) = (
            u16::from(fight.m.xp).saturating_mul(n),
            u16::from(fight.m.gold).saturating_mul(n),
        );
        self.say(&format!("VICTORY! {gx} XP|AND {gg} GOLD")).await;
        self.run.stats.xp = self.run.stats.xp.saturating_add(gx);
        self.run.stats.gold = self.run.stats.gold.saturating_add(gg);

        while self.level_up() {
            self.draw_status();
            self.sfx("WIN");
            self.say(&format!(
                "LEVEL UP! YOU ARE NOW|LEVEL {}",
                self.run.stats.level
            ))
            .await;
        }

        self.loot().await;
    }

    /// Raise the hero one level if the experience is enough. Returns whether it did.
    fn level_up(&mut self) -> bool {
        let hero = &self.p.player;
        let s = &mut self.run.stats;
        let next = hero.next_xp.get(usize::from(s.level.saturating_sub(1)));
        if next.is_none_or(|&need| s.xp < need) {
            return false;
        }

        let g = &hero.per_level;
        s.level = s.level.saturating_add(1);
        s.max_hp = s.max_hp.saturating_add(g.hp).min(99);
        s.max_mp = s.max_mp.saturating_add(g.mp).min(99);
        s.atk = s.atk.saturating_add(g.atk);
        s.df = s.df.saturating_add(g.df);
        s.hp = s.hp.saturating_add(g.hp).min(s.max_hp);
        s.mp = s.mp.saturating_add(g.mp).min(s.max_mp);
        true
    }

    /// The loot roll after a won battle.
    async fn loot(&mut self) {
        let loot = &self.p.loot;
        let Some(i) = self.p.consumables.iter().position(|c| c.id == loot.item) else {
            return;
        };

        let roll = self.run.rnd() % loot.one_in.max(1);
        let Some(n) = self.run.items.get_mut(i) else {
            return;
        };
        if roll != 0 || *n >= 99 {
            return;
        }

        *n += 1;
        self.sfx("PICKUP");
        let name = self
            .p
            .consumables
            .get(i)
            .map(|c| c.id.clone())
            .unwrap_or_default();
        self.say(&format!("YOU FOUND A {name}!")).await;
    }
}
