//! Passability, reachability and paths on a level, with `heuristic-search` flow fields.
//!
//! A cell is passable when it is an open cell, a door, a locked door or a secret wall, or a
//! wall that an `OPEN` action of the level opens. A person, a blocking prop or blocking
//! scenery makes a cell solid. The hero enters a level at its arrivals: the game start,
//! the targets of `STAIRS` from any level, and the targets of `TELE` on the level.

use std::collections::BTreeSet;

use heuristic_search::{FlowField, Limits, Predecessors};

use crate::model::{Cell, Facing, Level, Project};
use crate::script::{Action, walk};

/// The passable cells of one level, as a 4-connected grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    /// The width of the map in cells.
    width: u8,
    /// The height of the map in cells.
    height: u8,
    /// Whether each cell is passable, row by row. Length `width * height`.
    passable: Vec<bool>,
    /// The cells that a person, a blocking prop or blocking scenery fills.
    solid: BTreeSet<Cell>,
}

impl Grid {
    /// The grid of `level` in `project`, or `None` when its texture set is unknown.
    #[must_use]
    pub fn for_level(project: &Project, level: &Level) -> Option<Grid> {
        let theme = project.theme(&level.theme)?;
        let height = u8::try_from(level.map.len()).ok()?;
        let width = u8::try_from(level.map.iter().map(String::len).max().unwrap_or(0)).ok()?;
        let opened = opened_cells(project, level);
        let solid = solid_cells(project, level);

        let mut passable = Vec::with_capacity(usize::from(width) * usize::from(height));
        for y in 0..height {
            for x in 0..width {
                let cell = Cell::new(x, y);
                let open = level
                    .cell(cell)
                    .is_some_and(|ch| theme.cell_kind(ch).is_passage());
                passable.push((open || opened.contains(&cell)) && !solid.contains(&cell));
            }
        }

        Some(Grid {
            width,
            height,
            passable,
            solid,
        })
    }

    /// Whether the hero can stand on `cell`.
    #[must_use]
    pub fn is_passable(&self, cell: Cell) -> bool {
        self.index(cell)
            .and_then(|i| self.passable.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Whether a person, a blocking prop or blocking scenery fills `cell`.
    #[must_use]
    pub fn is_solid(&self, cell: Cell) -> bool {
        self.solid.contains(&cell)
    }

    /// All passable cells, row by row.
    pub fn passable_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        (0..self.height)
            .flat_map(move |y| (0..self.width).map(move |x| Cell::new(x, y)))
            .filter(|&c| self.is_passable(c))
    }

    /// The distances from the `sources` to all cells that connect to them.
    ///
    /// The search expands each cell at most once, so its work is bounded by the map size.
    #[must_use]
    pub fn reach(&self, sources: impl IntoIterator<Item = Cell>) -> Reach {
        let cells = u64::from(self.width) * u64::from(self.height);
        let field = FlowField::build(self, sources, Limits::expansions(cells.max(1)));
        Reach { field }
    }

    /// The index of `cell` in [`Grid::passable`], or `None` off the map.
    fn index(&self, cell: Cell) -> Option<usize> {
        (cell.x < self.width && cell.y < self.height)
            .then(|| usize::from(cell.y) * usize::from(self.width) + usize::from(cell.x))
    }
}

impl Predecessors for Grid {
    type Node = Cell;
    type Action = Facing;
    type Cost = u32;

    /// Moves are symmetric, so the predecessors of a cell are its passable neighbours. The
    /// action is the direction of the forward move from the neighbour into `node`.
    fn predecessors(&self, node: &Cell, mut emit: impl FnMut(Facing, Cell, u32)) {
        for dir in Facing::ALL {
            if let Some(n) = node.step(dir)
                && self.is_passable(n)
            {
                emit(dir.back(), n, 1);
            }
        }
    }
}

/// Distances from a set of source cells.
pub struct Reach {
    /// The flow field towards the sources.
    field: FlowField<Cell, Facing, u32>,
}

impl Reach {
    /// Whether `cell` connects to a source.
    #[must_use]
    pub fn is_reachable(&self, cell: Cell) -> bool {
        self.field.cost(&cell).is_some()
    }

    /// The number of steps from `cell` to the nearest source.
    #[must_use]
    pub fn distance(&self, cell: Cell) -> Option<u32> {
        self.field.cost(&cell)
    }

    /// The cells of a shortest path from the nearest source to `cell`, both included.
    #[must_use]
    pub fn path_to(&self, cell: Cell) -> Option<Vec<Cell>> {
        let mut states = self.field.path(&cell)?.states;
        states.reverse();
        Some(states)
    }
}

/// The cells that `OPEN` actions on `level` open: in its events, and in the talk of the
/// people on it.
#[must_use]
pub fn opened_cells(project: &Project, level: &Level) -> BTreeSet<Cell> {
    let mut out = BTreeSet::new();
    let mut visit = |a: &Action| {
        if let Action::Open { x, y } = a {
            out.insert(Cell::new(*x, *y));
        }
    };

    for event in &level.events {
        walk(&event.actions, &mut visit);
    }

    for obj in &level.objects {
        if let Some(npc) = project.npcs.iter().find(|n| n.id == obj.kind) {
            walk(&npc.talk, &mut visit);
        }
    }

    out
}

/// The cells that a person, a blocking prop or blocking scenery fills on `level`.
#[must_use]
pub fn solid_cells(project: &Project, level: &Level) -> BTreeSet<Cell> {
    let objects = level.objects.iter().map(|o| (&o.kind, o.cell()));
    let scenery = level.decor.iter().map(|d| (&d.kind, d.cell()));

    objects
        .chain(scenery)
        .filter(|(kind, _)| {
            project
                .kind(kind)
                .is_some_and(crate::model::KindRef::blocks)
        })
        .map(|(_, cell)| cell)
        .collect()
}

/// The cells where the hero enters the level at `index`: the game start, `STAIRS` targets
/// from all levels, and `TELE` targets of the level's events and of its people's talk.
#[must_use]
pub fn arrivals(project: &Project, index: usize) -> Vec<Cell> {
    let Some(level) = project.levels.get(index) else {
        return Vec::new();
    };
    let mut out = Vec::new();

    if project.start.level == level.id {
        out.push(project.start.cell());
    }

    for (li, other) in project.levels.iter().enumerate() {
        for event in &other.events {
            walk(&event.actions, |a| match a {
                Action::Stairs {
                    level: to, x, y, ..
                } if *to == level.id => out.push(Cell::new(*x, *y)),
                Action::Tele { x, y, .. } if li == index => out.push(Cell::new(*x, *y)),
                _ => {}
            });
        }
    }

    for obj in &level.objects {
        if let Some(npc) = project.npcs.iter().find(|n| n.id == obj.kind) {
            walk(&npc.talk, |a| {
                if let Action::Tele { x, y, .. } = a {
                    out.push(Cell::new(*x, *y));
                }
            });
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upstream sample game.
    fn sample() -> Project {
        crate::io::import_upstream_json(include_str!("../../../tests/fixtures/default.json"))
            .expect("the sample imports")
    }

    /// A level of the sample with a hand-made map.
    fn with_map(rows: &[&str]) -> (Project, Level) {
        let mut p = sample();
        let mut level = p.levels[0].clone();
        level.map = rows.iter().map(|r| (*r).to_owned()).collect();
        level.events.clear();
        level.objects.clear();
        level.decor.clear();
        p.levels[0] = level.clone();

        (p, level)
    }

    /// A wall splits a room; a door joins the halves.
    #[test]
    fn walls_split_and_doors_join() {
        let (p, level) = with_map(&["#######", "#..#..#", "#######"]);
        let grid = Grid::for_level(&p, &level).expect("the theme exists");
        let reach = grid.reach([Cell::new(1, 1)]);

        assert!(reach.is_reachable(Cell::new(2, 1)));
        assert!(!reach.is_reachable(Cell::new(4, 1)));

        let (p, level) = with_map(&["#######", "#..D..#", "#######"]);
        let grid = Grid::for_level(&p, &level).expect("the theme exists");
        let reach = grid.reach([Cell::new(1, 1)]);

        assert_eq!(reach.distance(Cell::new(5, 1)), Some(4));
        let path = reach.path_to(Cell::new(5, 1)).expect("a path exists");
        assert_eq!(path.first(), Some(&Cell::new(1, 1)));
        assert_eq!(path.last(), Some(&Cell::new(5, 1)));
        assert_eq!(path.len(), 5);
    }

    /// Blocking scenery makes its cell solid.
    #[test]
    fn blocking_scenery_is_solid() {
        let (mut p, mut level) = with_map(&["#####", "#...#", "#####"]);
        let blocker = p
            .decor
            .iter()
            .find(|d| d.blocks)
            .expect("the sample has a blocking kind");
        level.decor.push(crate::model::Scenery {
            kind: blocker.id.clone(),
            x: 2,
            y: 1,
        });
        p.levels[0] = level.clone();
        let grid = Grid::for_level(&p, &level).expect("the theme exists");

        assert!(grid.is_solid(Cell::new(2, 1)));
        assert!(!grid.reach([Cell::new(1, 1)]).is_reachable(Cell::new(3, 1)));
    }

    /// The start level has the start as an arrival.
    #[test]
    fn start_is_an_arrival() {
        let p = sample();
        let i = p
            .level_index(&p.start.level)
            .expect("the start level exists");

        assert!(arrivals(&p, i).contains(&p.start.cell()));
    }
}
