//! Checks of the font, HUD tiles, title, fixed texts and hero stats.

use super::{Checker, Loc, Tab};
use crate::model::{Font, Pixels, TitleMode};

/// Run all look and game-setting checks.
pub(super) fn check(c: &mut Checker<'_>) {
    check_font(c);
    check_hud(c);
    check_title(c);
    check_texts(c);
    check_hero(c);
}

/// Check that the font has one 7 by 7 glyph for each character, and its colours.
fn check_font(c: &mut Checker<'_>) {
    let f = &c.p.font;
    let loc = || Loc::tab(Tab::Font);
    let want: Vec<char> = Font::CHARS.chars().filter(|&ch| ch != ' ').collect();
    let got: Vec<char> = f.glyphs.keys().copied().collect();
    let mut want_sorted = want.clone();
    want_sorted.sort_unstable();

    c.need(want_sorted == got, loc, || {
        "font: one glyph for each character".to_owned()
    });
    for (ch, g) in &f.glyphs {
        let ok = g.is_well_formed(7, 7, false)
            && g.0
                .iter()
                .all(|r| r.bytes().all(|b| b == b'0' || b == b'1'));
        c.need(
            ok,
            || Loc::item(Tab::Font, &ch.to_string()),
            || format!("font glyph '{ch}': 7 rows of 7 bits"),
        );
    }

    let colors_ok = f.fg <= 15 && f.bg <= 15 && f.shadow.is_none_or(|s| s <= 15);
    c.need(colors_ok, loc, || {
        "font colours are palette slots 0-15".to_owned()
    });
}

/// Check the HUD tiles and palette.
fn check_hud(c: &mut Checker<'_>) {
    let p = c.p;
    let h = &p.hud;
    let tile = |px: &Pixels| px.is_well_formed(8, 8, false);
    let loc = || Loc::tab(Tab::Font);

    c.need(tile(&h.bg), loc, || {
        "HUD background tile: 8 rows of 8 palette digits".to_owned()
    });
    c.need(h.frame.len() == 8 && h.frame.iter().all(tile), loc, || {
        "HUD frame: 8 tiles of 8x8".to_owned()
    });
    c.need(tile(&h.arrow), loc, || {
        "battle arrow: 8 rows of 8 palette digits".to_owned()
    });
    c.need(
        p.palette(&p.hud_palette).is_some(),
        || Loc::tab(Tab::Palettes),
        || "HUD: pick a palette".to_owned(),
    );
}

/// Check the title screen.
fn check_title(c: &mut Checker<'_>) {
    let p = c.p;
    let t = &p.title;
    let game = || Loc::tab(Tab::Game);

    c.need(p.palette(&t.palette).is_some(), game, || {
        "title: unknown palette".to_owned()
    });
    match t.mode {
        TitleMode::Image => {
            let ok = t
                .image
                .as_ref()
                .is_some_and(|i| i.is_well_formed(64, 48, true));
            c.need(ok, game, || "title image: 64x48 pixels".to_owned());
        }
        TitleMode::Picture => {
            let ok = t
                .picture
                .as_ref()
                .is_some_and(|i| i.is_well_formed(128, 96, false));
            c.need(ok, game, || "title picture: 128x96 pixels".to_owned());
        }
        TitleMode::Logo => {}
    }

    if t.mode != TitleMode::Picture
        && let Some(level) = p.level(&p.start.level)
        && let Some(theme) = p.theme(&level.theme)
    {
        let open = level
            .cell(t.at)
            .is_some_and(|ch| !theme.cell_kind(ch).is_solid());
        c.need(open, game, || {
            "title: the turning view stands in a wall of the start level".to_owned()
        });
    }

    let glyph_or_space = |s: &str| {
        s.chars()
            .all(|ch| ch == ' ' || p.font.glyphs.contains_key(&ch))
    };
    let logo_ok = (1..=2).contains(&p.text.logo.len())
        && p.text
            .logo
            .iter()
            .all(|l| (1..=10).contains(&l.chars().count()) && glyph_or_space(l));
    c.need(logo_ok, game, || {
        "title logo: 1 or 2 lines of at most 10 letters/digits".to_owned()
    });
    let end = &p.text.the_end;
    let end_ok = (1..=10).contains(&end.chars().count()) && glyph_or_space(end);
    c.need(end_ok, game, || {
        "THE END text: at most 10 letters".to_owned()
    });
}

/// Check the intro and ending texts.
fn check_texts(c: &mut Checker<'_>) {
    let p = c.p;
    let game = || Loc::tab(Tab::Game);

    c.text(&p.text.intro, "intro text", game);
    c.need(p.text.ending.len() == 3, game, || {
        "3 ending texts".to_owned()
    });
    for (i, t) in p.text.ending.iter().enumerate() {
        c.text(t, &format!("ending text {}", i + 1), game);
    }
}

/// Check the hero's stats, level-up steps and spells.
fn check_hero(c: &mut Checker<'_>) {
    let h = &c.p.player;
    let game = || Loc::tab(Tab::Game);
    let stat = |v: u8| (1..=99).contains(&v);

    for (name, v) in [("hp", h.hp), ("mp", h.mp), ("atk", h.atk), ("df", h.df)] {
        c.need(stat(v), game, || format!("player {name}: 1-99"));
    }

    c.need(h.keys <= 9, game, || "player keys 0-9".to_owned());
    c.need((1..=40).contains(&h.next_xp.len()), game, || {
        "1 to 40 level-up steps".to_owned()
    });
    let rising = h.next_xp.windows(2).all(|w| w[0] < w[1]);
    let in_range = h.next_xp.iter().all(|&v| (1..=9999).contains(&v));
    c.need(rising && in_range, game, || {
        "XP steps must rise, 1-9999".to_owned()
    });

    let spells = [&h.heal, &h.fire];
    let spells_ok = spells
        .iter()
        .all(|s| s.mp <= 99 && s.base <= 99 && s.per_level <= 99);
    c.need(spells_ok, game, || "spells: 0-99".to_owned());
    let g = &h.per_level;
    let gains_ok = [g.hp, g.mp, g.atk, g.df].iter().all(|&v| v <= 99);
    c.need(gains_ok, game, || "level-up gains: 0-99".to_owned());
}

#[cfg(test)]
mod tests {
    use super::super::tests::{has, sample};
    use super::super::validate;

    /// A missing glyph, falling XP steps and a title in a wall are reported.
    #[test]
    fn look_problems() {
        let mut p = sample();
        p.font.glyphs.remove(&'A');
        p.player.next_xp = vec![10, 5];
        p.title.at = crate::model::Cell::new(0, 0);
        let d = validate(&p);

        assert!(has(&d, "one glyph for each character"));
        assert!(has(&d, "XP steps must rise"));
        assert!(has(&d, "the turning view stands in a wall"));
    }
}
