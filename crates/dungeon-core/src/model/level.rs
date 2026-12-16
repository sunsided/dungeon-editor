//! Levels: the map, events, objects, scenery and shop.

use serde::{Deserialize, Serialize};

use super::Cell;
use crate::script::Action;

/// A level of the dungeon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Level {
    /// The level id.
    pub id: String,
    /// The display name, up to 12 characters.
    pub name: String,
    /// The id of the texture set.
    pub theme: String,
    /// The id of the song.
    pub music: String,
    /// The id of the palette.
    pub palette: String,
    /// The map: one string per row, one ASCII character per cell. See [`super::Theme`].
    pub map: Vec<String>,
    /// The events on cells.
    pub events: Vec<Event>,
    /// The objects: monsters, props and people.
    pub objects: Vec<Placed>,
    /// The scenery pieces.
    pub decor: Vec<Scenery>,
    /// The shop of this level, if it has one.
    pub shop: Option<Shop>,
}

/// An event: a script that runs when the hero steps on a cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// The cell.
    pub at: Cell,
    /// The event runs only the first time.
    pub once: bool,
    /// The script.
    #[serde(rename = "do")]
    pub actions: Vec<Action>,
}

/// An object on a cell: a monster group, a prop or a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    /// The id of the monster, prop or person.
    pub kind: String,
    /// The column.
    pub x: u8,
    /// The row.
    pub y: u8,
    /// The group size of a monster (1 to 3), or a count for other kinds.
    pub count: u8,
}

/// A scenery piece on a cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scenery {
    /// The id of the scenery kind.
    pub kind: String,
    /// The column.
    pub x: u8,
    /// The row.
    pub y: u8,
}

/// The shop of a level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    /// The index of the best weapon for sale. All weapons up to it are for sale.
    pub weapons: u8,
    /// The index of the best armour for sale. All armours up to it are for sale.
    pub armors: u8,
    /// The consumable ids for sale.
    pub goods: Vec<String>,
    /// The price of a night at the inn, 0 to 9999.
    pub inn: u16,
}

impl Placed {
    /// The cell of the object.
    #[must_use]
    pub fn cell(&self) -> Cell {
        Cell::new(self.x, self.y)
    }
}

impl Scenery {
    /// The cell of the scenery piece.
    #[must_use]
    pub fn cell(&self) -> Cell {
        Cell::new(self.x, self.y)
    }
}

impl Level {
    /// The map character at `cell`, or `None` off the map.
    #[must_use]
    pub fn cell(&self, cell: Cell) -> Option<char> {
        let byte = *self
            .map
            .get(usize::from(cell.y))?
            .as_bytes()
            .get(usize::from(cell.x))?;
        Some(char::from(byte))
    }

    /// Set the map character at `cell` to the ASCII character `ch`.
    ///
    /// Returns `false` and changes nothing off the map, for a character that is not ASCII,
    /// or when the row is not ASCII at that place.
    pub fn set_cell(&mut self, cell: Cell, ch: char) -> bool {
        let x = usize::from(cell.x);
        let Some(row) = self.map.get_mut(usize::from(cell.y)) else {
            return false;
        };

        if !ch.is_ascii()
            || x >= row.len()
            || !row.is_char_boundary(x)
            || !row.is_char_boundary(x + 1)
        {
            return false;
        }

        let mut buf = [0u8; 4];
        row.replace_range(x..=x, ch.encode_utf8(&mut buf));
        true
    }

    /// The event at `cell`, if any.
    #[must_use]
    pub fn event_at(&self, cell: Cell) -> Option<&Event> {
        self.events.iter().find(|e| e.at == cell)
    }

    /// The object at `cell`, if any.
    #[must_use]
    pub fn object_at(&self, cell: Cell) -> Option<&Placed> {
        self.objects.iter().find(|o| o.cell() == cell)
    }

    /// The scenery piece at `cell`, if any.
    #[must_use]
    pub fn decor_at(&self, cell: Cell) -> Option<&Scenery> {
        self.decor.iter().find(|d| d.cell() == cell)
    }

    /// All cells of the map, row by row.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.map.iter().enumerate().flat_map(|(y, row)| {
            (0..row.len())
                .filter_map(move |x| Some(Cell::new(u8::try_from(x).ok()?, u8::try_from(y).ok()?)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A level with a 3 by 2 map and nothing else.
    fn tiny() -> Level {
        Level {
            id: "T".into(),
            name: "T".into(),
            theme: "T".into(),
            music: "T".into(),
            palette: "T".into(),
            map: vec!["###".into(), "#.#".into()],
            events: vec![],
            objects: vec![],
            decor: vec![],
            shop: None,
        }
    }

    /// Set and get of map cells agree, and off-map access fails.
    #[test]
    fn set_and_get_cells() {
        let mut l = tiny();
        assert!(l.set_cell(Cell::new(1, 0), 'D'));
        assert!(!l.set_cell(Cell::new(3, 0), 'D'));
        assert!(!l.set_cell(Cell::new(0, 0), 'é'));

        assert_eq!(l.cell(Cell::new(1, 0)), Some('D'));
        assert_eq!(l.cell(Cell::new(1, 1)), Some('.'));
        assert_eq!(l.cell(Cell::new(9, 9)), None);
        assert_eq!(l.cells().count(), 6);
    }
}
