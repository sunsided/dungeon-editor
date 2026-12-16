//! The whole sample quest, played only with buttons: a port of the original `play.py`.
//!
//! Monsters do not move and the hero is strong, so the route is fixed. Monsters on the route
//! are fought (FIGHT, or FIRE against ghosts). Route: the old guard, the secret wall, the
//! key, the locked door, the gardens, the stairs, the crypt, the mines with Brom's deal and
//! two levers, the catacombs, the Lich King, the crown, the ending, the title and the
//! automap.

use std::collections::BTreeSet;

use dungeon_core::game::{Button, Event, Prompt};
use dungeon_core::model::{Cell, Facing};

use crate::harness::Play;

/// The keep: the old guard, the secret passage, the iron key, the gardens, the stairs down.
fn keep(g: &mut Play) {
    let pot = g.item("POTION");
    g.talk_to(Cell::new(10, 8));
    assert_eq!(g.run().flags, BTreeSet::from(["MET_GUARD".to_owned()]));
    assert_eq!(g.item("POTION"), pot + 2, "the guard's two potions");

    g.walk_to(Cell::new(12, 5));
    g.use_toward(Facing::E);
    assert!(
        g.run().is_open(0, Cell::new(13, 5)),
        "the secret wall opened"
    );
    g.walk_to(Cell::new(14, 1));
    assert_eq!(g.run().keys, 1, "the key chamber");
    g.walk_to(Cell::new(14, 16));
    assert_eq!(g.run().keys, 0, "the locked door took the key");
    g.walk_to(Cell::new(1, 25));
    assert_eq!(g.run().keys, 1, "the key in the hedge maze");
    g.walk_to(Cell::new(26, 29));
    assert_eq!(g.run().keys, 0, "the mausoleum door");
    g.face(Facing::S);
    g.stairs("CRYPT", Cell::new(14, 14), Facing::N);
}

/// The crypt: Sister Mara, the silver key, the vaults, the stairs to the mines.
fn crypt(g: &mut Play) {
    g.talk_to(Cell::new(7, 9));
    assert!(g.flag("MET_MARA"));
    g.walk_to(Cell::new(29, 14));
    assert_eq!(g.run().keys, 1, "the silver key");
    g.walk_to(Cell::new(1, 17));
    assert_eq!(g.run().keys, 0, "into the deep vaults");
    g.walk_to(Cell::new(29, 29));
    g.face(Facing::S);
    g.stairs("MINES", Cell::new(1, 1), Facing::S);
}

/// The mines: Brom's deal, the locket for Mara, the two levers, the stairs down.
fn mines(g: &mut Play) {
    g.walk_to(Cell::new(2, 13));
    g.s.poke(|r| r.stats.gold = 100);
    g.settle();
    g.talk_to(Cell::new(1, 13));
    assert!(
        g.flag("MET_BROM") && g.flag("HAVE_LOCKET") && g.flag("SHORTCUT"),
        "Brom's flags"
    );
    assert!(
        g.run().is_open(2, Cell::new(8, 12)),
        "Brom's blast opened the shortcut"
    );
    assert_eq!(g.run().stats.gold, 70, "paid 30 gold");
    g.talk_to(Cell::new(1, 13));

    g.walk_to(Cell::new(1, 1));
    g.face(Facing::N);
    g.stairs("CRYPT", Cell::new(29, 29), Facing::N);
    let eli = g.item("ELIXIR");
    g.talk_to(Cell::new(7, 9));
    assert!(
        g.flag("LOCKET_RETURNED") && !g.flag("HAVE_LOCKET"),
        "the locket returned"
    );
    assert_eq!(g.item("ELIXIR"), eli + 1, "Mara's elixir");
    let s = g.run().stats;
    assert_eq!(s.hp, s.max_hp, "Mara's blessing heals");
    g.walk_to(Cell::new(29, 29));
    g.face(Facing::S);
    g.stairs("MINES", Cell::new(1, 1), Facing::S);

    g.walk_to(Cell::new(1, 11));
    g.use_toward(Facing::S);
    assert!(g.run().is_open(2, Cell::new(4, 13)), "the first lever");
    g.walk_to(Cell::new(29, 13));
    g.use_toward(Facing::E);
    assert!(g.run().is_open(2, Cell::new(20, 30)), "the second lever");
    g.refill();
    g.walk_to(Cell::new(26, 30));
    g.face(Facing::S);
    g.stairs("CATACOMBS", Cell::new(13, 13), Facing::W);
}

/// The catacombs: Sir Cedric, the bone key, the Lich King, the crown and the ending.
fn catacombs(g: &mut Play) {
    let pot = g.item("POTION");
    g.talk_to(Cell::new(12, 14));
    assert_eq!(
        g.item("POTION"),
        (pot + 3).min(99),
        "Cedric's three potions"
    );
    let r = g.run();
    assert!(
        !r.objects
            .iter()
            .any(|o| !o.gone && o.level == 3 && o.at == Cell::new(12, 14)),
        "Cedric fades away"
    );

    g.walk_to(Cell::new(29, 19));
    assert_eq!(g.run().keys, 1, "the bone key");
    g.refill();
    g.walk_to(Cell::new(5, 2));
    g.use_toward(Facing::W);
    g.walk_to(Cell::new(1, 2));
}

/// The ending, the title, a new game and the automap.
fn ending(g: &mut Play) {
    assert!(
        g.run().counters.kills >= g.battles,
        "every battle ended in kills"
    );
    for _ in 0..50 {
        if g.events.contains(&Event::Won) {
            break;
        }

        g.press(Button::Ok);
    }

    assert!(g.events.contains(&Event::Won), "the ending ran");
    assert_eq!(g.prompt(), Prompt::Title, "back on the title screen");

    g.press(Button::Start);
    assert_eq!(g.prompt(), Prompt::Explore, "a new game");
    g.press(Button::Back);
    g.choose(0);
    assert!(g.s.view().automap, "the automap is open");
    g.press(Button::Back);
    assert!(!g.s.view().automap, "the automap is closed");
}

/// The whole quest.
#[test]
fn playthrough() {
    let mut g = Play::new();
    g.settle();
    assert_eq!(g.prompt(), Prompt::Title, "the title screen");
    g.press(Button::Start);
    g.s.poke(|r| {
        r.quick = true;
        r.stats.atk = 60;
        r.stats.max_hp = 99;
        r.stats.hp = 99;
        r.stats.max_mp = 99;
        r.stats.mp = 99;
    });
    g.settle();

    keep(&mut g);
    crypt(&mut g);
    mines(&mut g);
    catacombs(&mut g);
    ending(&mut g);
    assert!(g.battles > 0, "the route has battles");
}
