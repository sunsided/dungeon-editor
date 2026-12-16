//! Menus out of battle: items, the merchant with shop and inn, the status screen, the pause
//! menu and the saved game. A port of the original `menus.c`.

use super::{Engine, Event};

/// The merchant's menu.
const SHOP_MENU: [&str; 4] = ["WEAPON", "ARMOR", "ITEMS", "INN"];

/// A yes/no question to buy.
const BUY_MENU: [&str; 2] = ["BUY", "NO"];

/// The pause menu.
const PAUSE_MENU: [&str; 4] = ["MAP", "ITEM", "STATUS", "SAVE"];

impl Engine<'_> {
    /// The attack with the weapon.
    pub(super) fn eff_atk(&self) -> u8 {
        let bonus = self
            .p
            .weapons
            .get(usize::from(self.run.weapon))
            .map_or(0, |w| w.bonus);
        self.run.stats.atk.saturating_add(bonus)
    }

    /// The defence with the armour.
    pub(super) fn eff_def(&self) -> u8 {
        let bonus = self
            .p
            .armors
            .get(usize::from(self.run.armor))
            .map_or(0, |a| a.bonus);
        self.run.stats.df.saturating_add(bonus)
    }

    /// Use one of consumable `i`. Returns `false` and says so when the hero has none.
    pub(super) fn use_item(&mut self, i: usize) -> bool {
        let Some(c) = self.p.consumables.get(i) else {
            return false;
        };
        let Some(n) = self.run.items.get_mut(i).filter(|n| **n > 0) else {
            self.message(&format!("YOU HAVE NO {}S", c.id));
            return false;
        };

        *n -= 1;
        let s = &mut self.run.stats;
        s.hp = s.hp.saturating_add(c.hp).min(s.max_hp);
        s.mp = s.mp.saturating_add(c.mp).min(s.max_mp);
        self.sfx(&c.sound);
        self.draw_status();
        self.draw_inventory();
        true
    }

    /// The item menu, in battle and from the pause menu. Returns whether an item was used.
    pub(super) async fn use_item_menu(&mut self) -> bool {
        let p = self.p;
        let summary: Vec<String> = p
            .consumables
            .iter()
            .zip(&self.run.items)
            .map(|(c, n)| format!("{} {n}", c.id))
            .collect();
        let mut names: Vec<&str> = p.consumables.iter().map(|c| c.id.as_str()).collect();
        names.push("BACK");

        self.message(&summary.join("  "));
        let Some(i) = self.menu(&names).await.filter(|&i| i < p.consumables.len()) else {
            return false;
        };

        if !self.use_item(i) {
            let text = format!(
                "YOU HAVE NO {}S",
                p.consumables.get(i).map_or("", |c| c.id.as_str())
            );
            self.say(&text).await;
            return false;
        }

        let text = p
            .consumables
            .get(i)
            .map(|c| c.use_text.clone())
            .unwrap_or_default();
        self.say(&text).await;
        true
    }

    /// Pay `cost` gold. Says so and returns `false` when the hero cannot.
    async fn pay(&mut self, cost: u16) -> bool {
        if self.run.stats.gold < cost {
            self.say("YOU CAN'T AFFORD THAT").await;
            return false;
        }

        self.run.stats.gold -= cost;
        self.sfx("PICKUP");
        self.draw_inventory();
        true
    }

    /// The merchant of the current level: weapons, armour, goods and the inn.
    pub(super) async fn shop(&mut self) {
        self.clear_ui();
        self.say("WELCOME, TRAVELLER!|WHAT WILL IT BE?").await;
        loop {
            self.message(&format!("YOUR GOLD: {}", self.run.stats.gold));
            match self.menu(&SHOP_MENU).await {
                Some(0) => self.offer(false).await,
                Some(1) => self.offer(true).await,
                Some(2) => self.goods().await,
                Some(3) => self.inn().await,
                _ => {
                    self.say("SAFE TRAVELS!").await;
                    return;
                }
            }
        }
    }

    /// Offer the next weapon or armour, if this merchant has it.
    async fn offer(&mut self, armor: bool) {
        let p = self.p;
        let shop = self.level().and_then(|l| l.shop.as_ref());
        let (cur, max, list) = if armor {
            (self.run.armor, shop.map_or(0, |s| s.armors), &p.armors)
        } else {
            (self.run.weapon, shop.map_or(0, |s| s.weapons), &p.weapons)
        };
        let next = cur.saturating_add(1);
        let Some(gear) = list.get(usize::from(next)).filter(|_| next <= max) else {
            self.say(if armor {
                "YOU WEAR THE BEST ARMOR|I HAVE"
            } else {
                "YOU CARRY THE FINEST|BLADE I HAVE"
            })
            .await;
            return;
        };

        let stat = if armor { "DEF" } else { "ATK" };
        self.message(&format!(
            "{} +{} {stat}|FOR {} GOLD. BUY IT?",
            gear.name, gear.bonus, gear.price
        ));
        if self.menu(&BUY_MENU).await != Some(0) || !self.pay(gear.price).await {
            return;
        }

        if armor {
            self.run.armor = next;
        } else {
            self.run.weapon = next;
        }

        self.say(&format!("YOU EQUIP THE {}", gear.name)).await;
    }

    /// The goods of this merchant.
    async fn goods(&mut self) {
        let p = self.p;
        let stock: Vec<usize> = self
            .level()
            .and_then(|l| l.shop.as_ref())
            .map(|s| {
                p.consumables
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| s.goods.contains(&c.id))
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default();

        loop {
            let prices: Vec<String> = stock
                .iter()
                .filter_map(|&i| p.consumables.get(i))
                .map(|c| format!("{} {}G", c.id, c.price))
                .collect();
            let mut names: Vec<&str> = stock
                .iter()
                .filter_map(|&i| p.consumables.get(i))
                .map(|c| c.id.as_str())
                .collect();
            names.push("BACK");

            self.message(&prices.join("  "));
            let Some(&i) = self.menu(&names).await.and_then(|sel| stock.get(sel)) else {
                return;
            };
            let Some(c) = p.consumables.get(i) else {
                return;
            };

            if self.pay(c.price).await {
                if let Some(n) = self.run.items.get_mut(i) {
                    super::Run::give(n, 1);
                }

                self.draw_inventory();
                self.say(&format!("ONE {}. ANYTHING ELSE?", c.id)).await;
            }
        }
    }

    /// The inn: a full heal for a price.
    async fn inn(&mut self) {
        let price = self
            .level()
            .and_then(|l| l.shop.as_ref())
            .map_or(0, |s| s.inn);
        self.message(&format!("A WARM BED FOR {price} GOLD.|STAY THE NIGHT?"));
        if self.menu(&BUY_MENU).await == Some(0) && self.pay(price).await {
            self.run.stats.hp = self.run.stats.max_hp;
            self.run.stats.mp = self.run.stats.max_mp;
            self.draw_status();
            self.sfx("MAGIC");
            self.say("YOU SLEEP SOUNDLY AND|WAKE FULLY RESTORED").await;
        }
    }

    /// The status screen: experience, attack, defence and equipment.
    async fn status_screen(&mut self) {
        self.draw_status_screen();
        self.wait_ok().await;
    }

    /// Draw the status screen with all its fields.
    pub(super) fn draw_status_screen(&mut self) {
        let p = self.p;
        self.draw_screen("status");
        self.draw_status();
        self.draw_items();
        let s = self.run.stats.clone();
        self.field_num('x', s.xp.min(9999), 4);
        if let Some(&next) = p.player.next_xp.get(usize::from(s.level.saturating_sub(1))) {
            self.field_num('q', next.min(9999), 4);
        }

        self.field_num('a', u16::from(self.eff_atk().min(99)), 2);
        self.field_num('d', u16::from(self.eff_def().min(99)), 2);
        let weapon = p
            .weapons
            .get(usize::from(self.run.weapon))
            .map_or("", |g| g.name.as_str());
        let armor = p
            .armors
            .get(usize::from(self.run.armor))
            .map_or("", |g| g.name.as_str());
        self.field_text('r', weapon);
        self.field_text('o', armor);
    }

    /// The pause menu: map, items, status and save.
    pub(super) async fn pause_menu(&mut self) {
        self.clear_ui();
        self.message("PAUSED");
        match self.menu(&PAUSE_MENU).await {
            Some(0) => {
                self.draw_explore_hud();
                self.open_automap();
                return;
            }
            Some(1) => {
                self.use_item_menu().await;
            }
            Some(2) => self.status_screen().await,
            Some(3) => {
                self.save_game();
                self.say("YOUR PROGRESS IS SAVED").await;
            }
            _ => {}
        }

        self.draw_explore_hud();
    }

    /// Save the game: the driver stores it.
    fn save_game(&mut self) {
        let run = self.run.clone();
        self.io.with(|s| s.save = Some(run.clone()));
        self.io.emit(Event::Save(Box::new(run)));
        self.sfx("PICKUP");
    }

    /// Whether a saved game exists.
    pub(super) fn has_save(&self) -> bool {
        self.io.with(|s| s.save.is_some())
    }

    /// Load the saved game. Returns `false` when there is none.
    pub(super) fn load_game(&mut self) -> bool {
        let Some(run) = self.io.with(|s| s.save.clone()) else {
            return false;
        };

        self.run = run;
        self.dead = false;
        self.map_open = false;
        self.battle_pending = None;
        self.lineup = None;
        self.enter_level();
        self.draw_explore_hud();
        self.redraw();
        true
    }
}
