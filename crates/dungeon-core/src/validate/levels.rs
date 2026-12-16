//! Checks of levels, their maps, objects, scenery, events and scripts.

use std::collections::{BTreeMap, BTreeSet};

use super::content::unique;
use super::text::{is_font_name, is_upper_word};
use super::{Checker, Loc, Tab};
use crate::model::{Cell, CellKind, Level, Project, Theme};
use crate::reach::{Grid, arrivals, solid_cells};
use crate::script::{Action, Cond, walk};

/// The most unreachable cells that one problem lists.
const LIST_CELLS: usize = 8;

/// Run all level checks.
pub(super) fn check(c: &mut Checker<'_>) {
    let p = c.p;
    let max = p.limits.levels;

    c.need(
        (1..=usize::from(max)).contains(&p.levels.len()),
        || Loc::tab(Tab::Levels),
        || format!("1 to {max} levels"),
    );
    c.need(
        unique(p.levels.iter().map(|l| l.id.as_str())),
        || Loc::tab(Tab::Levels),
        || "level ids must be unique".to_owned(),
    );

    for (li, level) in p.levels.iter().enumerate() {
        check_level(c, li, level);
    }

    check_people(c);
    check_flags(c);
    check_totals(c);
    check_bumps(c);
    check_start(c);
}

/// Check one level.
fn check_level(c: &mut Checker<'_>, li: usize, level: &Level) {
    let p = c.p;
    let id = &level.id;
    let loc = || Loc::level(id, None);
    let what = format!("level {id}");

    c.need(is_upper_word(id), loc, || {
        format!("{what}: ids are UPPERCASE words")
    });
    c.need(p.songs.iter().any(|s| s.id == level.music), loc, || {
        format!("{what}: unknown song {}", level.music)
    });
    c.need(p.palette(&level.palette).is_some(), loc, || {
        format!("{what}: unknown palette {}", level.palette)
    });
    c.need(is_font_name(&level.name, 12), loc, || {
        format!("{what}: name 1-12 font characters")
    });

    let Some(theme) = p.theme(&level.theme) else {
        c.err(
            loc(),
            format!("{what}: unknown texture set {}", level.theme),
        );
        return;
    };

    if !check_map(c, level, theme) {
        return;
    }

    check_objects(c, level, theme);
    check_decor(c, level, theme);
    check_events(c, level, theme);
    check_reach(c, li, level);
    check_shop(c, level);
}

/// Check the map size, its characters and its solid border. Returns whether the map is
/// usable for the cell checks that follow.
fn check_map(c: &mut Checker<'_>, level: &Level, theme: &Theme) -> bool {
    let size = usize::from(c.p.limits.map_size);
    let id = &level.id;
    let shaped = level.map.len() == size && level.map.iter().all(|r| r.len() == size);

    if !c.need(
        shaped,
        || Loc::level(id, None),
        || format!("level {id}: map must be {size}x{size}"),
    ) {
        return false;
    }

    let mut ok = true;
    for cell in level.cells() {
        let ch = level.cell(cell).unwrap_or(' ');
        if theme.cell_kind(ch) == CellKind::Unknown {
            ok = false;
            let msg = format!(
                "level {id}: map char '{ch}' at {},{} is not in texture set {}",
                cell.x, cell.y, theme.id
            );
            c.err(Loc::level(id, Some(cell)), msg);
        }
    }

    if ok
        && let Some(cell) = level
            .cells()
            .find(|&cell| is_border(cell, size) && !is_border_wall(level, theme, cell))
    {
        c.err(
            Loc::level(id, Some(cell)),
            format!(
                "level {id}: the border must be solid wall ({},{})",
                cell.x, cell.y
            ),
        );
        ok = false;
    }

    ok
}

/// Whether `cell` is on the border of a `size` by `size` map.
fn is_border(cell: Cell, size: usize) -> bool {
    let (x, y) = (usize::from(cell.x), usize::from(cell.y));
    x == 0 || y == 0 || x + 1 == size || y + 1 == size
}

/// Whether the border cell is a wall the hero cannot pass: not a door, locked door or
/// secret wall. Stairs count as wall.
fn is_border_wall(level: &Level, theme: &Theme, cell: Cell) -> bool {
    level.cell(cell).is_some_and(|ch| {
        let kind = theme.cell_kind(ch);
        kind.is_solid() && !kind.is_passage()
    })
}

/// Whether `cell` on `level` is not solid in `theme`.
fn is_open(level: &Level, theme: &Theme, cell: Cell) -> bool {
    level
        .cell(cell)
        .is_some_and(|ch| !theme.cell_kind(ch).is_solid())
}

/// Check the objects of a level.
fn check_objects(c: &mut Checker<'_>, level: &Level, theme: &Theme) {
    let p = c.p;
    let id = &level.id;
    let max = p.limits.objects_per_level;
    c.need(
        level.objects.len() <= usize::from(max),
        || Loc::level(id, None),
        || format!("level {id}: at most {max} objects"),
    );

    for o in &level.objects {
        let cell = o.cell();
        let loc = || Loc::level(id, Some(cell));
        let at = format!("level {id}: {} at {},{}", o.kind, o.x, o.y);
        let kind = p.kind(&o.kind);

        c.need(kind.is_some(), loc, || {
            format!("level {id}: unknown object kind {}", o.kind)
        });
        c.need(is_open(level, theme, cell), loc, || {
            format!("{at} is inside a wall")
        });
        match kind {
            Some(crate::model::KindRef::Monster(_)) => {
                c.need((1..=3).contains(&o.count), loc, || {
                    format!("{at}: group size 1-3")
                });
            }
            Some(crate::model::KindRef::Decor(_)) => {
                c.err(loc(), format!("{at}: scenery must be placed as scenery"));
            }
            _ => {}
        }

        let twice = level.objects.iter().filter(|x| x.cell() == cell).count() > 1;
        c.need(!twice, loc, || {
            format!("level {id}: two objects at {},{}", o.x, o.y)
        });
    }
}

/// Check the scenery of a level.
fn check_decor(c: &mut Checker<'_>, level: &Level, theme: &Theme) {
    let p = c.p;
    let id = &level.id;

    for d in &level.decor {
        let cell = d.cell();
        let loc = || Loc::level(id, Some(cell));
        let at = format!("level {id}: scenery {} at {},{}", d.kind, d.x, d.y);
        let Some(kind) = p.decor.iter().find(|k| k.id == d.kind) else {
            c.err(loc(), format!("level {id}: unknown scenery {}", d.kind));
            continue;
        };

        c.need(is_open(level, theme, cell), loc, || {
            format!("{at} is inside a wall")
        });
        c.need(level.object_at(cell).is_none(), loc, || {
            format!("{at} shares a cell with an object")
        });
        let twice = level.decor.iter().filter(|x| x.cell() == cell).count() > 1;
        c.need(!twice, loc, || {
            format!("level {id}: two scenery pieces at {},{}", d.x, d.y)
        });
        if kind.blocks {
            c.need(level.event_at(cell).is_none(), loc, || {
                format!(
                    "level {id}: event at {},{} under a solid {}",
                    d.x, d.y, d.kind
                )
            });
        }
    }
}

/// Check the events of a level and their scripts, and the stairs.
fn check_events(c: &mut Checker<'_>, level: &Level, theme: &Theme) {
    let id = &level.id;
    let size = c.p.limits.map_size;

    for e in &level.events {
        let cell = e.at;
        let what = format!("level {id} event at {},{}", cell.x, cell.y);
        let loc = || Loc::level(id, Some(cell));
        // Stairs may sit in the top and bottom border rows, so only the columns are inner.
        let inside = cell.x > 0 && cell.x < size.saturating_sub(1) && cell.y < size;

        c.need(inside, loc, || format!("{what}: off the map"));
        let twice = level.events.iter().filter(|x| x.at == cell).count() > 1;
        c.need(!twice, loc, || format!("{what}: two events on one cell"));
        c.need(!e.actions.is_empty(), loc, || format!("{what}: no actions"));
        if level.cell(cell) == Some('S') {
            let has_stairs = e.actions.iter().any(|a| matches!(a, Action::Stairs { .. }));
            c.need(has_stairs, loc, || {
                format!("{what}: an event on stairs must use STAIRS")
            });
        }

        let ctx = ScriptCtx {
            level,
            theme,
            cell,
            what: &what,
            loc: Loc::level(id, Some(cell)),
        };
        check_script(c, &ctx, &e.actions);
    }

    check_npc_scripts(c, level, theme);
    for cell in level.cells().filter(|&cl| level.cell(cl) == Some('S')) {
        c.need(
            level.event_at(cell).is_some(),
            || Loc::level(id, Some(cell)),
            || format!("level {id}: stairs at {},{} lead nowhere", cell.x, cell.y),
        );
    }
}

/// Check the talk scripts of the people on a level, in the context of their cells.
fn check_npc_scripts(c: &mut Checker<'_>, level: &Level, theme: &Theme) {
    for o in &level.objects {
        let Some(npc) = c.p.npcs.iter().find(|n| n.id == o.kind) else {
            continue;
        };

        let what = format!("level {} {} at {},{}", level.id, o.kind, o.x, o.y);
        let mut loc = Loc::item(Tab::Npcs, &npc.id);
        loc.level = Some(level.id.clone());
        loc.cell = Some(o.cell());
        let ctx = ScriptCtx {
            level,
            theme,
            cell: o.cell(),
            what: &what,
            loc,
        };
        check_script(c, &ctx, &npc.talk);
    }
}

/// Where a script runs.
struct ScriptCtx<'a> {
    /// The level.
    level: &'a Level,
    /// The texture set of the level.
    theme: &'a Theme,
    /// The cell of the event or person.
    cell: Cell,
    /// A label for messages.
    what: &'a str,
    /// The place for problems.
    loc: Loc,
}

/// Check every action of a script, nested ones included.
fn check_script(c: &mut Checker<'_>, ctx: &ScriptCtx<'_>, actions: &[Action]) {
    let mut all = Vec::new();
    walk(actions, |a| all.push(a));

    for a in all {
        check_action(c, ctx, a);
    }
}

/// Check one action.
fn check_action(c: &mut Checker<'_>, ctx: &ScriptCtx<'_>, action: &Action) {
    let project = c.p;
    let w = ctx.what;
    let loc = || ctx.loc.clone();
    let item_ok = |id: &str| project.consumable(id).is_some();

    match action {
        Action::Say(t) | Action::Msg(t) | Action::Ask { question: t, .. } => c.text(t, w, loc),
        Action::If { cond, .. } => check_cond(c, ctx, cond),
        Action::Item { id, count } | Action::TakeItem { id, count } => {
            c.need(item_ok(id), loc, || format!("{w}: unknown item {id}"));
            c.need((1..=99).contains(count), loc, || {
                format!("{w}: item count 1-99")
            });
        }
        Action::Keys(n) => {
            c.need((1..=99).contains(n), loc, || format!("{w}: keys 1-99"));
        }
        Action::Gold(n) | Action::Pay(n) => {
            c.need(*n > 0, loc, || format!("{w}: gold 1-65535"));
        }
        Action::Set(f) | Action::Clear(f) => {
            c.need(is_upper_word(f), loc, || {
                format!("{w}: flag names are UPPERCASE words, not '{f}'")
            });
        }
        Action::Tele { x, y, .. } => {
            let open = is_open(ctx.level, ctx.theme, Cell::new(*x, *y));
            c.need(open, loc, || {
                format!("{w}: teleport target {x},{y} is a wall")
            });
        }
        Action::Stairs { level, x, y, .. } => check_stairs(c, ctx, level, Cell::new(*x, *y)),
        Action::Take => {
            c.need(ctx.level.object_at(ctx.cell).is_some(), loc, || {
                format!("{w}: TAKE but no object here")
            });
        }
        Action::Open { x, y } => {
            let cell = Cell::new(*x, *y);
            let ok = !is_open(ctx.level, ctx.theme, cell)
                && ctx.level.cell(cell).is_some_and(|ch| ch != 'S');
            c.need(ok, loc, || {
                format!("{w}: OPEN target {x},{y} must be a wall")
            });
        }
        Action::Sound(s) => {
            c.need(project.sounds.iter().any(|x| &x.id == s), loc, || {
                format!("{w}: unknown sound {s}")
            });
        }
        Action::Heal | Action::Shop | Action::Win => {}
    }
}

/// Check a condition of `IF`.
fn check_cond(c: &mut Checker<'_>, ctx: &ScriptCtx<'_>, cond: &Cond) {
    let w = ctx.what;
    let loc = || ctx.loc.clone();

    match cond.base().0 {
        Cond::Flag(f) => {
            c.need(is_upper_word(f), loc, || {
                format!("{w}: flag names are UPPERCASE words, not '{f}'")
            });
        }
        Cond::Item { id, .. } => {
            c.need(c.p.consumable(id).is_some(), loc, || {
                format!("{w}: IF on unknown item '{id}'")
            });
        }
        Cond::Keys(_) | Cond::Gold(_) | Cond::Not(_) => {}
    }
}

/// Check the target of a `STAIRS` action.
fn check_stairs(c: &mut Checker<'_>, ctx: &ScriptCtx<'_>, to: &str, cell: Cell) {
    let p = c.p;
    let w = ctx.what;
    let loc = || ctx.loc.clone();
    let Some(target) = p.level(to) else {
        c.err(loc(), format!("{w}: stairs to unknown level {to}"));
        return;
    };
    let Some(theme) = p.theme(&target.theme) else {
        return;
    };

    match target.cell(cell) {
        None => c.err(loc(), format!("{w}: stairs arrive off the map")),
        Some(ch) => {
            let kind = theme.cell_kind(ch);
            let in_wall = kind.is_solid() && !kind.is_passage();
            c.need(!in_wall, loc, || {
                format!("{w}: stairs arrive in a wall ({to} {},{})", cell.x, cell.y)
            });
        }
    }
}

/// Check that every passable cell of the level connects to an arrival.
fn check_reach(c: &mut Checker<'_>, li: usize, level: &Level) {
    let p = c.p;
    let id = &level.id;
    let starts = arrivals(p, li);
    let Some(grid) = Grid::for_level(p, level) else {
        return;
    };

    if starts.is_empty() {
        c.err(
            Loc::level(id, None),
            format!("level {id}: nothing leads here (add stairs from another level)"),
        );
        return;
    }

    for &a in &starts {
        c.need(
            !grid.is_solid(a),
            || Loc::level(id, Some(a)),
            || {
                format!(
                    "level {id}: you arrive at {},{} inside a solid decoration",
                    a.x, a.y
                )
            },
        );
    }

    let reach = grid.reach(starts.iter().copied());
    let lost: Vec<Cell> = grid
        .passable_cells()
        .filter(|&cl| !reach.is_reachable(cl))
        .collect();
    if let Some(&first) = lost.first() {
        c.err(
            Loc::level(id, Some(first)),
            unreachable_msg(p, level, &lost),
        );
    }
}

/// The message for unreachable cells: the first few cells and a hint about solid objects.
fn unreachable_msg(p: &Project, level: &Level, lost: &[Cell]) -> String {
    let cells: Vec<String> = lost
        .iter()
        .take(LIST_CELLS)
        .map(|cl| format!("{},{}", cl.x, cl.y))
        .collect();
    let more = if lost.len() > LIST_CELLS { " ..." } else { "" };
    let hint = if solid_cells(p, level).is_empty() {
        ""
    } else {
        " (solid scenery, people and blocking props count as walls)"
    };

    format!(
        "level {}: unreachable cells {}{more}{hint}",
        level.id,
        cells.join(" ")
    )
}

/// Check the shop of a level, and that a merchant has one.
fn check_shop(c: &mut Checker<'_>, level: &Level) {
    let p = c.p;
    let id = &level.id;
    let loc = || Loc::level(id, None);

    if let Some(sh) = &level.shop {
        let stock_ok =
            usize::from(sh.weapons) < p.weapons.len() && usize::from(sh.armors) < p.armors.len();
        c.need(stock_ok, loc, || {
            format!("level {id}: shop stock past the item lists")
        });
        let goods_ok = sh.goods.iter().all(|g| p.consumable(g).is_some());
        c.need(goods_ok, loc, || {
            format!("level {id}: shop sells an unknown item")
        });
        c.need(sh.inn <= 9999, loc, || {
            format!("level {id}: inn price 0-9999")
        });
    }

    let merchant = level
        .objects
        .iter()
        .any(|o| p.props.iter().any(|x| x.id == o.kind && x.shop));
    if merchant {
        c.need(level.shop.is_some(), loc, || {
            format!("level {id}: a merchant but no shop")
        });
    }
}

/// Check people's names and talk scripts.
fn check_people(c: &mut Checker<'_>) {
    for n in &c.p.npcs {
        let loc = || Loc::item(Tab::Npcs, &n.id);
        c.need(
            n.name.chars().count() <= 14 && is_font_name(&n.name, 14),
            loc,
            || format!("person {}: name 1-14 font characters", n.id),
        );
        c.need(!n.talk.is_empty(), loc, || {
            format!("person {}: needs a talk script", n.id)
        });
    }
}

/// Check quest flags: their number, and that each tested flag is set somewhere.
fn check_flags(c: &mut Checker<'_>) {
    let p = c.p;
    let mut set = BTreeSet::new();
    let mut tested: BTreeMap<&str, String> = BTreeMap::new();
    let mut all = BTreeSet::new();

    p.walk_scripts(|a, label| match a {
        Action::Set(f) | Action::Clear(f) => {
            set.insert(f.as_str());
            all.insert(f.as_str());
        }
        Action::If { cond, .. } => {
            if let Cond::Flag(f) = cond.base().0 {
                tested.entry(f.as_str()).or_insert_with(|| label.to_owned());
                all.insert(f.as_str());
            }
        }
        _ => {}
    });

    let max = p.limits.flags;
    c.need(
        all.len() <= usize::from(max),
        || Loc::tab(Tab::Levels),
        || format!("at most {max} quest flags"),
    );
    for (f, label) in tested {
        if !set.contains(f) {
            c.err(
                Loc::tab(Tab::Levels),
                format!("quest flag {f} is tested but nothing ever SETs it ({label})"),
            );
        }
    }
}

/// Check the game-wide counts of events, objects and scenery.
fn check_totals(c: &mut Checker<'_>) {
    let p = c.p;
    let lim = &p.limits;
    let events: usize = p.levels.iter().map(|l| l.events.len()).sum();
    let objects: usize = p.levels.iter().map(|l| l.objects.len()).sum();
    let decor: usize = p.levels.iter().map(|l| l.decor.len()).sum();
    let loc = || Loc::tab(Tab::Levels);

    c.need(events <= usize::from(lim.events), loc, || {
        format!("at most {} events in the whole game ({events})", lim.events)
    });
    c.need(objects <= usize::from(lim.objects), loc, || {
        format!(
            "at most {} objects in the whole game ({objects}); scenery doesn't count",
            lim.objects
        )
    });
    c.need(decor <= usize::from(lim.decor), loc, || {
        format!("at most {} scenery pieces", lim.decor)
    });
}

/// Check the bump messages of props and scenery.
fn check_bumps(c: &mut Checker<'_>) {
    let p = c.p;
    for x in &p.props {
        if let Some(b) = &x.bump {
            c.text(b, &format!("prop {}", x.id), || {
                Loc::item(Tab::Props, &x.id)
            });
        }
    }

    for x in &p.decor {
        if let Some(b) = &x.bump {
            c.text(b, &format!("scenery {}", x.id), || {
                Loc::item(Tab::Decor, &x.id)
            });
        }
    }
}

/// Check the start position.
fn check_start(c: &mut Checker<'_>) {
    let p = c.p;
    let game = || Loc::tab(Tab::Game);
    let Some(level) = p.level(&p.start.level) else {
        c.err(game(), "start: pick a level");
        return;
    };
    let Some(theme) = p.theme(&level.theme) else {
        return;
    };

    c.need(is_open(level, theme, p.start.cell()), game, || {
        "start: you begin inside a wall".to_owned()
    });
}

#[cfg(test)]
mod tests {
    use super::super::tests::{has, sample};
    use super::super::validate;
    use crate::model::{Cell, Facing};
    use crate::script::{Action, Cond};

    /// An open cell that no arrival connects to is reported.
    #[test]
    fn unreachable_cells() {
        let mut p = sample();
        let id = p.levels[0].id.clone();
        let level = &mut p.levels[0];
        level.events.clear();
        level.objects.clear();
        level.decor.clear();
        for cell in level.cells().collect::<Vec<_>>() {
            level.set_cell(cell, '#');
        }

        for cell in [Cell::new(1, 1), Cell::new(2, 1), Cell::new(5, 5)] {
            level.set_cell(cell, '.');
        }

        p.start.level = id.clone();
        p.start.x = 1;
        p.start.y = 1;
        for other in &mut p.levels {
            for e in &mut other.events {
                e.actions
                    .retain(|a| !matches!(a, Action::Stairs { level, .. } if *level == id));
            }
        }

        assert!(has(&validate(&p), "unreachable cells 5,5"));
    }

    /// A hole in the border is reported.
    #[test]
    fn border_hole() {
        let mut p = sample();
        p.levels[0].set_cell(Cell::new(5, 0), '.');

        assert!(has(&validate(&p), "the border must be solid wall"));
    }

    /// Script problems: unknown level, bad item, unset flag.
    #[test]
    fn script_problems() {
        let mut p = sample();
        p.levels[0].events[0].actions.extend([
            Action::Stairs {
                level: "NOWHERE".into(),
                x: 1,
                y: 1,
                face: Facing::N,
            },
            Action::Item {
                id: "NOPE".into(),
                count: 1,
            },
            Action::If {
                cond: Cond::Flag("NEVER_SET".into()),
                then: vec![],
                otherwise: vec![],
            },
        ]);
        let d = validate(&p);

        assert!(has(&d, "stairs to unknown level NOWHERE"));
        assert!(has(&d, "unknown item NOPE"));
        assert!(has(&d, "quest flag NEVER_SET is tested"));
    }

    /// An object in a wall and two objects on a cell are reported.
    #[test]
    fn object_placement() {
        let mut p = sample();
        let mut o = p.levels[0].objects[0].clone();
        o.x = 0;
        o.y = 0;
        p.levels[0].objects.push(o.clone());
        p.levels[0].objects.push(o);
        let d = validate(&p);

        assert!(has(&d, "is inside a wall"));
        assert!(has(&d, "two objects at 0,0"));
    }

    /// A merchant on a level without a shop is reported.
    #[test]
    fn merchant_needs_shop() {
        let mut p = sample();
        let li = p
            .levels
            .iter()
            .position(|l| l.objects.iter().any(|o| o.kind == "MERCHANT"))
            .expect("the sample has a merchant");
        p.levels[li].shop = None;

        assert!(has(&validate(&p), "a merchant but no shop"));
    }
}
