//! The merchant, the pause menu, a save, death and continue, CONTINUE from the title, and
//! the target arrow: a port of the original `shop_save.py`.

use dungeon_core::game::{Button, Event, Prompt, Run};
use dungeon_core::model::{Cell, Facing};

use crate::harness::Play;

/// Put the hero on `cell` facing `face`, then settle.
fn place(g: &mut Play, cell: Cell, face: Facing) {
    g.s.poke(move |r| {
        r.at = cell;
        r.face = face;
    });
    g.settle();
}

/// The hero's gold.
fn gold(g: &Play) -> u16 {
    g.run().stats.gold
}

/// Buy a weapon, armour, a potion and an ether, then a night at the inn.
fn merchant(g: &mut Play) {
    place(g, Cell::new(11, 9), Facing::N);
    g.press(Button::Right);
    assert_eq!(g.at().1, Facing::E);
    g.s.poke(|r| r.stats.gold = 244);
    g.settle();
    g.press(Button::Up);
    assert_eq!(g.at().0, Cell::new(11, 9), "the merchant blocks the way");

    g.press(Button::Ok);
    g.choose(0);
    g.choose(0);
    assert_eq!((g.run().weapon, gold(g)), (1, 214), "the weapon");
    g.choose(1);
    g.choose(0);
    assert_eq!((g.run().armor, gold(g)), (1, 189), "the armour");
    g.choose(2);
    g.choose(0);
    assert_eq!((g.item("POTION"), gold(g)), (2, 179), "a potion");
    g.choose(1);
    assert_eq!((g.item("ETHER"), gold(g)), (1, 154), "an ether");
    g.press(Button::Back);

    g.s.poke(|r| r.stats.hp = 5);
    g.settle();
    g.choose(3);
    g.choose(0);
    assert_eq!((g.run().stats.hp, gold(g)), (24, 146), "the inn");
    g.press(Button::Back);
    assert_eq!(g.prompt(), Prompt::Explore, "the shop closed");
}

/// The status screen, the ether from the item menu, and the save.
fn pause_menu(g: &mut Play) -> Run {
    g.press(Button::Back);
    g.choose(2);
    assert_eq!(g.prompt(), Prompt::Wait, "the status screen");
    g.press(Button::Ok);

    g.s.poke(|r| r.stats.mp = 0);
    g.settle();
    g.press(Button::Back);
    g.choose(1);
    g.choose(1);
    assert_eq!((g.item("ETHER"), g.run().stats.mp), (0, 6), "the ether");

    g.press(Button::Back);
    g.choose(3);
    g.events
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::Save(run) => Some(run.as_ref().clone()),
            _ => None,
        })
        .expect("the game saved")
}

/// Spoil the state, die in battle, and continue from the save.
fn die_and_continue(g: &mut Play) {
    g.s.poke(|r| {
        r.weapon = 0;
        r.items[0] = 0;
        r.at = Cell::new(5, 13);
        r.face = Facing::E;
        r.stats.hp = 1;
        r.stats.df = 0;
        r.stats.atk = 1;
        r.stats.gold = 0;
    });
    g.settle();
    g.press(Button::Up);
    assert!(g.s.view().lineup.is_some(), "a battle starts");
    g.drive();
    assert_eq!(g.prompt(), Prompt::Dead, "the hero fell");

    g.press(Button::Ok);
    let r = g.run();
    assert_eq!(
        (r.stats.gold, r.weapon, r.armor, g.item("POTION")),
        (146, 1, 1, 2),
        "the saved inventory"
    );
    assert_eq!(
        (r.at, r.face, r.stats.hp, r.stats.atk),
        (Cell::new(11, 9), Facing::E, 24, 6),
        "the saved hero"
    );
    assert_eq!(g.prompt(), Prompt::Explore, "playing again");
}

/// A new session with the save offers CONTINUE on the title.
fn continue_from_title(save: Run) {
    let mut g = Play::with_save(Some(save));
    g.settle();
    g.press(Button::Start);
    assert!(matches!(g.prompt(), Prompt::Menu { ref items, .. } if items[0] == "CONTINUE"));
    g.choose(0);
    let r = g.run();
    assert_eq!(
        (r.stats.gold, r.weapon, r.at, r.level),
        (146, 1, Cell::new(11, 9), 0),
        "continued"
    );
}

/// Three bats: FIGHT asks which one, and Right moves the arrow.
fn target_arrow() {
    let mut g = Play::new();
    g.settle();
    g.press(Button::Start);
    place(&mut g, Cell::new(9, 7), Facing::E);
    g.press(Button::Up);
    let lineup = g.s.view().lineup.clone().expect("a battle starts");
    assert_eq!(lineup.foes.len(), 3, "three bats");
    g.choose(0);
    assert_eq!(g.prompt(), Prompt::Target, "which one?");
    assert_eq!(g.s.view().lineup.as_ref().and_then(|l| l.arrow), Some(0));
    g.press(Button::Right);
    assert_eq!(
        g.s.view().lineup.as_ref().and_then(|l| l.arrow),
        Some(1),
        "the arrow moved"
    );
}

/// The whole test, in the order of the original.
#[test]
fn shop_save() {
    let mut g = Play::new();
    g.settle();
    g.press(Button::Start);

    merchant(&mut g);
    let save = pause_menu(&mut g);
    die_and_continue(&mut g);
    continue_from_title(save);
    target_arrow();
}
