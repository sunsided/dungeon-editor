//! Level map generation with `amaze`.
//!
//! A generator fills the inside of a map with floor and wall. The border stays wall, so the
//! result always passes the border check. Floors use the texture set's "opened doors
//! become" cell, walls its first wall.

use amaze::dungeon::{DungeonType, DungeonWalkGenerator};
use amaze::generators::RecursiveBacktracker4;
use amaze::preamble::{GridCoord2D, TileType};

use crate::model::{Cell, Theme};

/// The shape of a generated map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    /// Organic caverns from an unconstrained random walk.
    Caverns,
    /// Long corridors that join rectangular rooms.
    Rooms,
    /// Winding corridors with a few rooms.
    Winding,
    /// Separate rooms joined by corridors.
    Chambers,
    /// A perfect maze of one-cell corridors.
    Maze,
}

impl Style {
    /// All styles, in menu order.
    pub const ALL: [Style; 5] = [
        Style::Caverns,
        Style::Rooms,
        Style::Winding,
        Style::Chambers,
        Style::Maze,
    ];

    /// The display name of the style.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Caverns => "Caverns",
            Self::Rooms => "Rooms",
            Self::Winding => "Winding",
            Self::Chambers => "Chambers",
            Self::Maze => "Maze",
        }
    }
}

/// The settings of one generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// The shape of the map.
    pub style: Style,
    /// The random seed. The same seed gives the same map.
    pub seed: u64,
    /// For dungeon styles: the part of the inside that becomes floor, in percent, 5 to 90.
    pub fill_percent: u8,
}

/// A generated map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// The map rows, `size` rows of `size` characters.
    pub map: Vec<String>,
    /// The first floor cell, row by row: a good start or stairs target.
    pub first_floor: Cell,
}

/// An error of generation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GenerateError {
    /// The texture set has no wall or no open cell for "opened doors become".
    #[error("the texture set needs a wall and an open cell for 'opened doors become'")]
    Theme,
    /// The map is smaller than 5 by 5 cells.
    #[error("the map must be at least 5x5 cells")]
    TooSmall,
    /// The generator made no floor.
    #[error("the generator made no floor; try another seed")]
    NoFloor,
}

/// Generate a `size` by `size` map for `theme`.
///
/// # Errors
///
/// Returns [`GenerateError`] for a texture set without the needed cells, a map that is too
/// small, or a result without floor.
pub fn generate(theme: &Theme, size: u8, params: Params) -> Result<Generated, GenerateError> {
    let wall = theme
        .walls
        .first()
        .map(|w| w.ch)
        .ok_or(GenerateError::Theme)?;
    let floor = theme
        .opens
        .iter()
        .find(|o| o.ch == theme.open_as)
        .map(|o| o.ch)
        .ok_or(GenerateError::Theme)?;
    if size < 5 {
        return Err(GenerateError::TooSmall);
    }

    let inner = usize::from(size) - 2;
    let open = match params.style {
        Style::Maze => maze_cells(inner, params.seed),
        dungeon => dungeon_cells(dungeon, inner, params),
    };

    build(size, &open, wall, floor)
}

/// The floor mask of the inside, row by row, from a perfect maze.
///
/// Maze cell `(x, y)` sits at `(2x, 2y)`; an open passage fills the cell between two cells.
fn maze_cells(inner: usize, seed: u64) -> Vec<bool> {
    let cells = inner.div_ceil(2);
    let maze = RecursiveBacktracker4::new_from_seed(seed).generate(cells, cells);
    let mut open = vec![false; inner * inner];
    let mut mark = |x: usize, y: usize| {
        if x < inner && y < inner {
            open[y * inner + x] = true;
        }
    };

    for c in maze.coords() {
        mark(2 * c.x, 2 * c.y);
        for n in maze.open_neighbors(c) {
            mark(c.x + n.x, c.y + n.y);
        }
    }

    open
}

/// The floor mask of the inside, row by row, from a dungeon walk.
fn dungeon_cells(style: Style, inner: usize, params: Params) -> Vec<bool> {
    let kind = match style {
        Style::Rooms => DungeonType::Rooms,
        Style::Winding => DungeonType::Winding,
        Style::Chambers => DungeonType::Chambers,
        Style::Caverns | Style::Maze => DungeonType::Caverns,
    };
    let percent = usize::from(params.fill_percent.clamp(5, 90));
    let floors = (inner * inner * percent / 100).max(1);
    let grid = DungeonWalkGenerator::new_from_seed(kind, params.seed)
        .with_dynamic_resize(false)
        .generate(inner, inner, floors);

    (0..inner * inner)
        .map(|i| grid.get(GridCoord2D::new(i % inner, i / inner)) == Some(TileType::Floor))
        .collect()
}

/// Put the inside mask into a map with a wall border.
fn build(size: u8, open: &[bool], wall: char, floor: char) -> Result<Generated, GenerateError> {
    let n = usize::from(size);
    let inner = n - 2;
    let mut map = Vec::with_capacity(n);
    let mut first = None;

    for y in 0..n {
        let mut row = String::with_capacity(n);
        for x in 0..n {
            let inside = x > 0 && y > 0 && x <= inner && y <= inner;
            let is_floor = inside
                && open
                    .get((y - 1) * inner + (x - 1))
                    .copied()
                    .unwrap_or(false);
            if is_floor && first.is_none() {
                first = Some((x, y));
            }

            row.push(if is_floor { floor } else { wall });
        }

        map.push(row);
    }

    let (x, y) = first.ok_or(GenerateError::NoFloor)?;
    let cell = Cell::new(
        u8::try_from(x).map_err(|_| GenerateError::TooSmall)?,
        u8::try_from(y).map_err(|_| GenerateError::TooSmall)?,
    );

    Ok(Generated {
        map,
        first_floor: cell,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::import_upstream_json;
    use crate::validate::validate;

    /// Every style makes a level that validates when the start is on its first floor.
    #[test]
    fn generated_levels_validate() {
        let base = import_upstream_json(include_str!("../../../tests/fixtures/default.json"))
            .expect("the sample imports");

        for style in Style::ALL {
            let mut p = base.clone();
            let li = p
                .level_index(&p.start.level)
                .expect("the start level exists");
            let theme = p
                .theme(&p.levels[li].theme)
                .expect("the theme exists")
                .clone();
            let params = Params {
                style,
                seed: 7,
                fill_percent: 40,
            };
            let g = generate(&theme, 32, params).expect("generation works");

            let level = &mut p.levels[li];
            level.map = g.map;
            level.events.clear();
            level.objects.clear();
            level.decor.clear();
            p.start.x = g.first_floor.x;
            p.start.y = g.first_floor.y;
            p.title.at = g.first_floor;
            for other in &mut p.levels {
                for e in &mut other.events {
                    e.actions.retain(|a| !matches!(a, crate::script::Action::Stairs { level, .. } if *level == base.start.level));
                }
            }

            let mine: Vec<_> = validate(&p)
                .into_iter()
                .filter(|d| d.loc.level.as_deref() == Some(base.start.level.as_str()))
                .collect();
            assert!(mine.is_empty(), "{}: {mine:#?}", style.name());
        }
    }
}
