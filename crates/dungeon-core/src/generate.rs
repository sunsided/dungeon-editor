//! Level map generation with `amaze`.
//!
//! A generator fills a map with floor and wall. The border stays wall, so the result always
//! passes the border check. Floors use the texture set's "opened doors become" cell, walls
//! its first wall.
//!
//! The cell-based styles ([`Style::Maze`], [`Style::RoomsAndMazes`]) put cells on odd tiles
//! with walls between them, and fill the whole map. The tile-based styles fill the inside.

use amaze::dungeon::rooms_and_mazes::tiles_from_passages;
use amaze::dungeon::{BspDungeon, DungeonGrid, DungeonType, DungeonWalkGenerator, RoomsAndMazes};
use amaze::generators::{MazeGenerator, RecursiveBacktracker};
use amaze::postprocess::braid;
use amaze::preamble::{GridCoord2D, TileType};
use amaze::topology::SquareTopology;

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
    /// A maze of one-cell corridors. [`Params::loops_percent`] opens dead ends into loops.
    Maze,
    /// Rooms in a maze of corridors, dead ends removed (Bob Nystrom's "Rooms and Mazes").
    RoomsAndMazes,
    /// Rooms in the leaves of a binary space partition, joined by corridors.
    Bsp,
}

impl Style {
    /// All styles, in menu order.
    pub const ALL: [Style; 7] = [
        Style::Caverns,
        Style::Rooms,
        Style::Winding,
        Style::Chambers,
        Style::Maze,
        Style::RoomsAndMazes,
        Style::Bsp,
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
            Self::RoomsAndMazes => "Rooms and mazes",
            Self::Bsp => "BSP rooms",
        }
    }

    /// Whether [`Params::fill_percent`] applies: the random-walk styles.
    #[must_use]
    pub fn uses_fill(self) -> bool {
        matches!(
            self,
            Self::Caverns | Self::Rooms | Self::Winding | Self::Chambers
        )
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
    /// For [`Style::Maze`]: the chance that a dead end opens into a loop, in percent, 0 to
    /// 100. 0 gives a perfect maze, 100 a maze without dead ends.
    pub loops_percent: u8,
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

    let (grid, offset) = tiles(usize::from(size), params);
    build(size, &grid, offset, wall, floor)
}

/// The tiles of `params.style` for a `size` map, and the offset of the grid in the map.
fn tiles(size: usize, params: Params) -> (DungeonGrid, usize) {
    let inner = size - 2;
    let cells = (size - 1) / 2;
    let seed = params.seed;
    match params.style {
        Style::Maze => (maze(cells, params), 0),
        Style::RoomsAndMazes => (RoomsAndMazes::new(seed).generate(cells, cells), 0),
        Style::Bsp => (
            BspDungeon::new(seed)
                .with_sizes(6, 3)
                .generate(inner, inner),
            1,
        ),
        walk => (walk_tiles(walk, inner, params), 1),
    }
}

/// A `cells` by `cells` maze, braided by [`Params::loops_percent`], as tiles.
fn maze(cells: usize, params: Params) -> DungeonGrid {
    let mut passages =
        RecursiveBacktracker::new(params.seed).generate(SquareTopology::new(cells, cells));
    let chance = f64::from(params.loops_percent.min(100)) / 100.0;
    if chance > 0.0 {
        braid(&mut passages, chance, params.seed.wrapping_add(1));
    }

    tiles_from_passages(&passages)
}

/// The tiles of the inside from a dungeon walk.
fn walk_tiles(style: Style, inner: usize, params: Params) -> DungeonGrid {
    let kind = match style {
        Style::Rooms => DungeonType::Rooms,
        Style::Winding => DungeonType::Winding,
        Style::Chambers => DungeonType::Chambers,
        _ => DungeonType::Caverns,
    };
    let percent = usize::from(params.fill_percent.clamp(5, 90));
    let floors = (inner * inner * percent / 100).max(1);
    DungeonWalkGenerator::new_from_seed(kind, params.seed)
        .with_dynamic_resize(false)
        .generate(inner, inner, floors)
}

/// Put the floor tiles of `grid`, shifted by `offset`, into a map with a wall border.
fn build(
    size: u8,
    grid: &DungeonGrid,
    offset: usize,
    wall: char,
    floor: char,
) -> Result<Generated, GenerateError> {
    let n = usize::from(size);
    let mut map = Vec::with_capacity(n);
    let mut first = None;

    for y in 0..n {
        let mut row = String::with_capacity(n);
        for x in 0..n {
            let inside = x > 0 && y > 0 && x < n - 1 && y < n - 1;
            let is_floor = inside
                && x >= offset
                && y >= offset
                && grid.get(GridCoord2D::new(x - offset, y - offset)) == Some(TileType::Floor);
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
                loops_percent: 30,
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
