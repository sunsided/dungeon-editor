//! Checks of sizes, object kinds, items, sounds, palettes and texture sets.

use std::collections::BTreeSet;

use super::text::{is_font_name, is_upper_word};
use super::{Checker, Loc, Tab};
use crate::model::{KindRef, Pixels, Sound, Theme};

/// Run all content checks.
pub(super) fn check(c: &mut Checker<'_>) {
    check_sizes(c);
    check_kinds(c);
    check_monsters(c);
    check_items(c);
    check_sounds(c);
    check_palettes(c);
    for theme in &c.p.themes {
        check_theme(c, theme);
    }

    check_theme_list(c);
}

/// Whether `ids` has no repeats.
pub(super) fn unique<'a>(ids: impl IntoIterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    ids.into_iter().all(|id| seen.insert(id))
}

/// Whether `n` is 1 to `max`.
fn count_ok(n: usize, max: u16) -> bool {
    (1..=usize::from(max)).contains(&n)
}

/// Check the sprite size classes.
fn check_sizes(c: &mut Checker<'_>) {
    let max = c.p.limits.sizes;
    let n = c.p.sizes.len();
    c.need(
        count_ok(n, max),
        || Loc::tab(Tab::Monsters),
        || format!("1 to {max} sprite sizes"),
    );

    for s in &c.p.sizes {
        let ok = s.height > 0.0 && s.height <= 2.0 && (-1.0..=1.0).contains(&s.lift);
        c.need(
            ok,
            || Loc::item(Tab::Monsters, &s.id),
            || format!("size {}: height 0-2, lift -1..1", s.id),
        );
    }
}

/// All object kinds of the project, in upstream order.
fn kinds<'a>(c: &Checker<'a>) -> Vec<KindRef<'a>> {
    let p = c.p;
    p.monsters
        .iter()
        .map(KindRef::Monster)
        .chain(p.props.iter().map(KindRef::Prop))
        .chain(p.npcs.iter().map(KindRef::Npc))
        .chain(p.decor.iter().map(KindRef::Decor))
        .collect()
}

/// Check ids, sizes and sprites of all object kinds.
fn check_kinds(c: &mut Checker<'_>) {
    let all = kinds(c);
    let spr = usize::from(c.p.limits.sprite);
    let max_kinds = c.p.limits.kinds;

    c.need(
        unique(all.iter().map(KindRef::id)),
        || Loc::tab(Tab::Monsters),
        || "monsters, props, people and scenery need different ids".to_owned(),
    );
    c.need(
        all.len() <= usize::from(max_kinds),
        || Loc::tab(Tab::Monsters),
        || format!("at most {max_kinds} kinds (monsters + props + people + scenery)"),
    );

    for k in &all {
        let (id, tab) = (k.id(), kind_tab(k));
        let loc = || Loc::item(tab, id);
        c.need(is_upper_word(id), loc, || {
            format!("{id}: ids are UPPERCASE words")
        });
        c.need(c.p.size(k.size()).is_some(), loc, || {
            format!("{id}: unknown size {}", k.size())
        });
        for sprite in kind_sprites(k) {
            c.need(sprite.is_well_formed(spr, spr, true), loc, || {
                format!("{id}: sprite must be {spr}x{spr}")
            });
        }
    }

    let max_mon = c.p.limits.monsters;
    c.need(
        c.p.monsters.len() <= usize::from(max_mon),
        || Loc::tab(Tab::Monsters),
        || format!("at most {max_mon} monsters"),
    );
}

/// The editor tab of a kind.
fn kind_tab(k: &KindRef<'_>) -> Tab {
    match k {
        KindRef::Monster(_) => Tab::Monsters,
        KindRef::Prop(_) => Tab::Props,
        KindRef::Npc(_) => Tab::Npcs,
        KindRef::Decor(_) => Tab::Decor,
    }
}

/// All sprites of a kind: two for a monster, one for others.
fn kind_sprites<'a>(k: &KindRef<'a>) -> Vec<&'a Pixels> {
    match k {
        KindRef::Monster(m) => vec![&m.idle, &m.strike],
        KindRef::Prop(x) => vec![&x.sprite],
        KindRef::Npc(x) => vec![&x.sprite],
        KindRef::Decor(x) => vec![&x.sprite],
    }
}

/// Check monster names, texts, stats and special attacks.
fn check_monsters(c: &mut Checker<'_>) {
    for m in &c.p.monsters {
        let what = format!("monster {}", m.id);
        let loc = || Loc::item(Tab::Monsters, &m.id);
        let n = m.name.chars().count();
        c.need((1..=14).contains(&n), loc, || {
            format!("{what}: name 1-14 characters (battle panel)")
        });

        let lines = [
            format!("{} 3 {}!", m.group, m.plural),
            format!("A {} APPEARS!", m.name),
            format!("THE {} HITS YOU|FOR 99 DAMAGE", m.name),
            format!("YOU HIT THE {} FOR 999!", m.name),
            format!("FIRE BURNS THE {} FOR 999!", m.name),
            format!("THE {} MISSES", m.name),
            format!("THE {}{}", m.name, m.death),
            m.attack.clone(),
        ];
        for line in &lines {
            c.text(line, &what, loc);
        }

        if let Some(sp) = &m.spell {
            c.need(sp.every >= 1 && sp.rnd >= 1, loc, || {
                format!("{what}: special attack (every >= 1, random >= 1)")
            });
            c.text(
                &format!("THE {} {} 99 DAMAGE!", m.name, sp.text),
                &what,
                loc,
            );
        }

        c.need(m.run <= 100, loc, || {
            format!("{what}: flee chance is a percentage")
        });
        c.need(m.hp >= 1, loc, || format!("{what}: hp must be 1-255"));
    }
}

/// Check weapons, armours, consumables and loot.
fn check_items(c: &mut Checker<'_>) {
    let p = c.p;
    let lim = &p.limits;
    let items = || Loc::tab(Tab::Items);

    c.need(
        count_ok(p.consumables.len(), lim.consumables),
        items,
        || format!("1 to {} consumables", lim.consumables),
    );
    c.need(
        p.consumable(&p.loot.item).is_some() && p.loot.one_in >= 1,
        items,
        || "loot: pick an item and a 1-in-N chance (1-255)".to_owned(),
    );
    c.need(
        count_ok(p.weapons.len(), lim.weapons) && count_ok(p.armors.len(), lim.armors),
        items,
        || {
            format!(
                "1 to {} weapons and 1 to {} armours",
                lim.weapons, lim.armors
            )
        },
    );

    for g in p.weapons.iter().chain(&p.armors) {
        c.need(is_font_name(&g.name, 12), items, || {
            format!("item name \"{}\": 1-12 font characters", g.name)
        });
    }

    for i in &p.consumables {
        let loc = || Loc::item(Tab::Items, &i.id);
        let what = format!("consumable {}", i.id);
        c.need(is_font_name(&i.id, 12), loc, || {
            format!("{what}: name 1-12 font characters")
        });
        c.need(
            i.hud.chars().count() == 3 && is_font_name(&i.hud, 3),
            loc,
            || format!("{what}: HUD label must be 3 characters"),
        );
        c.text(&i.use_text, &what, loc);
        c.need(p.sounds.iter().any(|s| s.id == i.sound), loc, || {
            format!("{what}: unknown sound {}", i.sound)
        });
        c.need(i.hp <= 99 && i.mp <= 99 && i.start <= 99, loc, || {
            format!("{what}: hp/mp/start 0-99")
        });
    }

    let first = p.consumables.first().map_or("", |i| i.id.as_str());
    c.text(
        &format!("MAP  L/R STEP MODE|UP DRINK {first}  C EXIT"),
        "automap help (first consumable's name)",
        items,
    );
}

/// Check the sound effects.
fn check_sounds(c: &mut Checker<'_>) {
    let p = c.p;
    let sounds = || Loc::tab(Tab::Sounds);
    let roles_ok = Sound::ENGINE_ROLES
        .iter()
        .enumerate()
        .all(|(i, r)| p.sounds.get(i).is_some_and(|s| s.id == *r));

    c.need(roles_ok, sounds, || {
        format!("sounds must start with {}", Sound::ENGINE_ROLES.join(" "))
    });
    c.need(p.sounds.len() <= usize::from(p.limits.sfx), sounds, || {
        format!("at most {} sounds", p.limits.sfx)
    });
    c.need(
        unique(p.sounds.iter().map(|s| s.id.as_str())),
        sounds,
        || "sound names must be unique".to_owned(),
    );

    for s in &p.sounds {
        let loc = || Loc::item(Tab::Sounds, &s.id);
        c.need(s.priority <= 15, loc, || {
            format!("sound {}: priority 0-15", s.id)
        });
        c.need(s.rate > 0, loc, || {
            format!("sound {}: sample rate must be above 0", s.id)
        });
        let has_samples = s.samples().is_ok_and(|v| !v.is_empty());
        c.need(has_samples, loc, || format!("sound {}: no sample", s.id));
    }
}

/// Check the palettes.
fn check_palettes(c: &mut Checker<'_>) {
    let p = c.p;
    let max = p.limits.palettes;
    let cmax = p.limits.color_max();

    c.need(
        count_ok(p.palettes.len(), max) && unique(p.palettes.iter().map(|x| x.id.as_str())),
        || Loc::tab(Tab::Palettes),
        || format!("1 to {max} palettes with unique names"),
    );

    for pal in &p.palettes {
        let loc = || Loc::item(Tab::Palettes, &pal.id);
        let colors_ok =
            pal.colors.len() == 16 && pal.colors.iter().all(|c| c.iter().all(|&v| v <= cmax));
        c.need(colors_ok, loc, || {
            format!("palette {}: 16 colours, 0-{cmax} per channel", pal.id)
        });
        let shade_ok = pal.shade.len() == 16 && pal.shade.iter().all(|&v| v <= 15);
        c.need(shade_ok, loc, || {
            format!("palette {}: shading is 16 palette slots", pal.id)
        });
    }
}

/// Check the list of texture sets.
fn check_theme_list(c: &mut Checker<'_>) {
    let p = c.p;
    let max = p.limits.themes;
    let loc = || Loc::tab(Tab::Themes);

    c.need(count_ok(p.themes.len(), max), loc, || {
        format!("1 to {max} texture sets")
    });
    c.need(unique(p.themes.iter().map(|t| t.id.as_str())), loc, || {
        "texture set ids must be unique".to_owned()
    });
}

/// Check one texture set: texture sizes, floors and ceilings, and map characters.
fn check_theme(c: &mut Checker<'_>, t: &Theme) {
    let lim = &c.p.limits;
    let (tw, tf) = (usize::from(lim.wall_tex), usize::from(lim.flat_tex));
    let (sw, sh) = (usize::from(lim.sky_w), usize::from(lim.sky_h));
    let tn = &t.id;
    let loc = || Loc::item(Tab::Themes, tn);
    let tex = |c: &mut Checker<'_>, px: &Pixels, w: usize, h: usize, what: &str| {
        c.need(px.is_well_formed(w, h, false), loc, || {
            format!("texture set {tn}: {what} must be {w}x{h} opaque pixels")
        });
    };

    if !c.need((1..=4).contains(&t.walls.len()), loc, || {
        format!("texture set {tn}: 1 to 4 plain walls")
    }) {
        return;
    }

    for w in &t.walls {
        tex(c, &w.tex, tw, tw, &format!("wall '{}'", w.ch));
    }

    tex(c, &t.door, tw, tw, "door");
    tex(c, &t.locked, tw, tw, "locked");
    tex(c, &t.stairs, tw, tw, "stairs");
    if let Some(e) = &t.extra {
        tex(c, &e.tex, tw, tw, "extra wall");
    }

    for f in &t.flats {
        tex(c, &f.tex, tf, tf, &format!("floor/ceiling '{}'", f.name));
    }

    tex(c, &t.sky, sw, sh, "sky");
    check_theme_cells(c, t);
}

/// Check the floors, ceilings and map characters of a texture set.
fn check_theme_cells(c: &mut Checker<'_>, t: &Theme) {
    let tn = &t.id;
    let loc = || Loc::item(Tab::Themes, tn);
    let n = t.flats.len();

    c.need((1..=5).contains(&n), loc, || {
        format!("texture set {tn}: 1 to 5 floor/ceiling textures")
    });
    c.need(unique(t.flats.iter().map(|f| f.name.as_str())), loc, || {
        format!("texture set {tn}: floor/ceiling names must be unique")
    });
    for o in &t.opens {
        let ok =
            t.flat(&o.floor).is_some() && o.ceil.as_deref().is_none_or(|ce| t.flat(ce).is_some());
        c.need(ok, loc, || {
            format!(
                "texture set {tn}: open '{}' names an unknown floor/ceiling",
                o.ch
            )
        });
    }

    c.need(!t.opens.is_empty(), loc, || {
        format!("texture set {tn}: needs at least one open cell type")
    });

    let own: Vec<char> = t
        .walls
        .iter()
        .map(|w| w.ch)
        .chain(t.opens.iter().map(|o| o.ch))
        .chain(t.extra.as_ref().map(|e| e.ch))
        .collect();
    let mut seen = BTreeSet::new();
    let clash = own
        .iter()
        .any(|&ch| !seen.insert(ch) || Theme::FIXED.contains(&ch) || ch == ' ' || !ch.is_ascii());
    c.need(!clash, loc, || {
        let list: Vec<String> = own.iter().map(char::to_string).collect();
        format!("texture set {tn}: map characters clash: {}", list.join(" "))
    });
    c.need(t.opens.iter().any(|o| o.ch == t.open_as), loc, || {
        format!("texture set {tn}: 'opened doors become' must be an open cell type")
    });
}

#[cfg(test)]
mod tests {
    use super::super::tests::{has, sample};
    use super::super::validate;
    use crate::model::Pixels;

    /// Duplicate ids across kinds are reported.
    #[test]
    fn duplicate_kind_ids() {
        let mut p = sample();
        p.props[0].id = p.monsters[0].id.clone();

        assert!(has(&validate(&p), "need different ids"));
    }

    /// A wrong texture size is reported.
    #[test]
    fn wrong_texture_size() {
        let mut p = sample();
        p.themes[0].door = Pixels::filled(8, 8, 1);

        assert!(has(&validate(&p), "door must be 64x64"));
    }

    /// An unknown consumable sound, and a missing engine sound, are reported.
    #[test]
    fn sounds() {
        let mut p = sample();
        p.consumables[0].sound = "NOPE".into();
        p.sounds.remove(0);
        let d = validate(&p);

        assert!(has(&d, "unknown sound NOPE"));
        assert!(has(&d, "sounds must start with"));
    }

    /// A palette channel above the colour depth is reported.
    #[test]
    fn palette_channel_range() {
        let mut p = sample();
        p.palettes[0].colors[0] = [8, 0, 0];

        assert!(has(&validate(&p), "0-7 per channel"));
    }

    /// A monster text that does not fit is reported.
    #[test]
    fn monster_text_fit() {
        let mut p = sample();
        p.monsters[0].attack = "A VERY LONG ATTACK TEXT THAT GOES ON|AND ON AND ON|AND ON".into();

        assert!(has(&validate(&p), "does not fit"));
    }
}
