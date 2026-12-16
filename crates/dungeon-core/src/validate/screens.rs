//! Checks of the screen layouts and of field widths against the content.

use std::collections::BTreeMap;

use super::{Checker, Loc, Tab};
use crate::screens::{Layout, Rect};

/// Fields that must have an exact width.
const EXACT_FIELDS: &str = "hplkgxqadfti";

/// Parse the layouts, record their problems, and set the message width.
pub(super) fn check(c: &mut Checker<'_>) {
    match Layout::parse(&c.p.screens) {
        Ok(layout) => {
            c.msg_w = layout.message_width();
            check_field_widths(c, &layout);
        }
        Err(errors) => {
            for e in errors {
                let mut loc = Loc::screen(e.screen);
                loc.id = e.row.map(|r| format!("row {r}"));
                c.err(loc, format!("screens: {}", e.msg));
            }
        }
    }
}

/// The width of the longest menu row: each entry takes its length plus 2.
fn menu_width(c: &Checker<'_>) -> usize {
    let p = c.p;
    let entry = |s: &str| s.chars().count() + 2;
    let fixed: [&[&str]; 5] = [
        &["MAP", "ITEM", "STATUS", "SAVE"],
        &["WEAPON", "ARMOR", "ITEMS", "INN"],
        &["BUY", "NO"],
        &["FIGHT", "MAGIC", "ITEM", "RUN"],
        &["CONTINUE", "NEW GAME"],
    ];
    let spells = entry(&format!("HEAL {}MP", p.player.heal.mp))
        + entry(&format!("FIRE {}MP", p.player.fire.mp))
        + entry("BACK");
    let items = p.consumables.iter().map(|i| entry(&i.id)).sum::<usize>() + entry("BACK");
    let shops = p
        .levels
        .iter()
        .filter_map(|l| l.shop.as_ref())
        .map(|s| s.goods.iter().map(|g| entry(g)).sum::<usize>() + entry("BACK"));

    fixed
        .iter()
        .map(|m| m.iter().map(|s| entry(s)).sum())
        .chain([spells, items])
        .chain(shops)
        .max()
        .unwrap_or(0)
}

/// The minimum (or exact) width of each field for this content.
fn field_minimums(c: &Checker<'_>) -> BTreeMap<char, usize> {
    let p = c.p;
    let longest = |it: &mut dyn Iterator<Item = usize>| it.max().unwrap_or(0);
    let mut m: BTreeMap<char, usize> = [
        ('h', 5),
        ('p', 5),
        ('l', 2),
        ('k', 1),
        ('g', 4),
        ('x', 4),
        ('q', 4),
        ('a', 2),
        ('d', 2),
        ('f', 3),
        ('t', 5),
        ('s', 22),
        ('w', 24),
    ]
    .into_iter()
    .collect();

    m.insert('i', (6 * p.consumables.len()).saturating_sub(1));
    m.insert(
        'n',
        longest(&mut p.levels.iter().map(|l| l.name.chars().count())),
    );
    m.insert(
        'e',
        longest(&mut p.monsters.iter().map(|x| x.name.chars().count())) + 3,
    );
    m.insert(
        'r',
        longest(&mut p.weapons.iter().map(|x| x.name.chars().count())),
    );
    m.insert(
        'o',
        longest(&mut p.armors.iter().map(|x| x.name.chars().count())),
    );
    m.insert('u', menu_width(c));
    m
}

/// The tab and wording for a field that content makes too narrow.
fn field_owner(f: char) -> Option<(Tab, &'static str)> {
    Some(match f {
        'n' => (Tab::Levels, "a level name"),
        'e' => (Tab::Monsters, "a monster name"),
        'r' => (Tab::Items, "a weapon name"),
        'o' => (Tab::Items, "an armour name"),
        'u' => (Tab::Items, "a menu (item / shop names)"),
        'i' => (Tab::Items, "the number of consumables"),
        _ => return None,
    })
}

/// Check every field of every screen against the width its content needs.
fn check_field_widths(c: &mut Checker<'_>, layout: &Layout) {
    let mins = field_minimums(c);

    for (name, screen) in &layout.screens {
        for (&f, &Rect { w, .. }) in &screen.fields {
            let Some(&need) = mins.get(&f) else { continue };
            let exact = EXACT_FIELDS.contains(f);
            let ok = if exact { w == need } else { w >= need };
            if ok {
                continue;
            }

            let how = if exact { "exactly" } else { "at least" };
            let detail = format!("field '{f}' on [{name}] is {w} wide, it needs {how} {need}");
            match field_owner(f) {
                Some((tab, what)) => c.err(
                    Loc::tab(tab),
                    format!("{what} is too long for the screen: {detail}"),
                ),
                None => c.err(Loc::screen(Some(name)), detail),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{has, sample};
    use super::super::validate;

    /// A weapon name that is too long for the status screen is reported.
    #[test]
    fn long_weapon_name() {
        let mut p = sample();
        p.weapons[0].name = "VERYLONGSWORD".into();

        assert!(has(&validate(&p), "a weapon name is too long"));
    }

    /// A broken layout is reported.
    #[test]
    fn broken_layout() {
        let mut p = sample();
        p.screens = p.screens.replace("[title]", "[tittle]");

        assert!(has(&validate(&p), "unknown screen"));
    }
}
