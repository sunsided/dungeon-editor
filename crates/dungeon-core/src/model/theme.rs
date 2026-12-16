//! Texture sets and the meaning of map characters.

use serde::{Deserialize, Serialize};

use super::Pixels;

/// A texture set: the look of the map characters of a level.
///
/// The characters `D`, `L`, `S` and `X` are fixed: door, locked door, stairs and secret wall.
/// Walls, the extra wall and open cells have their own characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    /// The texture set id.
    pub id: String,
    /// One to four plain walls.
    pub walls: Vec<Wall>,
    /// The door texture.
    pub door: Pixels,
    /// The locked door texture.
    pub locked: Pixels,
    /// The stairs texture.
    pub stairs: Pixels,
    /// An optional extra wall.
    pub extra: Option<Wall>,
    /// One to five floor and ceiling textures.
    pub flats: Vec<Flat>,
    /// The open cell types: each one is a floor and a ceiling (or sky).
    pub opens: Vec<OpenCell>,
    /// The sky texture.
    pub sky: Pixels,
    /// The open cell character that an opened door or wall becomes.
    pub open_as: char,
}

/// A wall type of a texture set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wall {
    /// The map character.
    pub ch: char,
    /// The texture.
    pub tex: Pixels,
}

/// A floor or ceiling texture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flat {
    /// The texture name, unique in its texture set.
    pub name: String,
    /// The texture.
    pub tex: Pixels,
}

/// An open cell type: a floor with a ceiling or open sky.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenCell {
    /// The map character.
    pub ch: char,
    /// The name of the floor texture.
    pub floor: String,
    /// The name of the ceiling texture, or `None` for open sky.
    pub ceil: Option<String>,
}

/// What a map character is in a texture set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind<'a> {
    /// A plain wall, with its index in [`Theme::walls`].
    Wall(usize),
    /// A door. It opens when the hero walks into it.
    Door,
    /// A locked door. It needs a key.
    Locked,
    /// Stairs. An event on the cell moves the hero.
    Stairs,
    /// A secret wall. It looks like the first wall and opens when the hero walks into it.
    Secret,
    /// The extra wall.
    Extra,
    /// An open cell.
    Open(&'a OpenCell),
    /// A character that the texture set does not define.
    Unknown,
}

impl CellKind<'_> {
    /// Whether the cell is solid: everything except open cells and unknown characters.
    #[must_use]
    pub fn is_solid(&self) -> bool {
        !matches!(self, Self::Open(_) | Self::Unknown)
    }

    /// Whether the hero can pass through the cell: open cells, doors, locked doors and
    /// secret walls.
    #[must_use]
    pub fn is_passage(&self) -> bool {
        matches!(
            self,
            Self::Open(_) | Self::Door | Self::Locked | Self::Secret
        )
    }
}

impl Theme {
    /// The fixed map characters: door, locked door, stairs and secret wall.
    pub const FIXED: [char; 4] = ['D', 'L', 'S', 'X'];

    /// What the map character `ch` is in this texture set.
    #[must_use]
    pub fn cell_kind(&self, ch: char) -> CellKind<'_> {
        if let Some(i) = self.walls.iter().position(|w| w.ch == ch) {
            return CellKind::Wall(i);
        }

        match ch {
            'D' => return CellKind::Door,
            'L' => return CellKind::Locked,
            'S' => return CellKind::Stairs,
            'X' => return CellKind::Secret,
            _ => {}
        }

        if self.extra.as_ref().is_some_and(|e| e.ch == ch) {
            return CellKind::Extra;
        }

        self.opens
            .iter()
            .find(|o| o.ch == ch)
            .map_or(CellKind::Unknown, CellKind::Open)
    }

    /// The floor or ceiling texture with the name `name`.
    #[must_use]
    pub fn flat(&self, name: &str) -> Option<&Flat> {
        self.flats.iter().find(|f| f.name == name)
    }

    /// The wall texture for a solid cell kind, or `None` for open and unknown cells.
    #[must_use]
    pub fn wall_texture(&self, kind: CellKind<'_>) -> Option<&Pixels> {
        match kind {
            CellKind::Wall(i) => self.walls.get(i).map(|w| &w.tex),
            CellKind::Door => Some(&self.door),
            CellKind::Locked => Some(&self.locked),
            CellKind::Stairs => Some(&self.stairs),
            CellKind::Secret => self.walls.first().map(|w| &w.tex),
            CellKind::Extra => self.extra.as_ref().map(|w| &w.tex),
            CellKind::Open(_) | CellKind::Unknown => None,
        }
    }

    /// All map characters that this texture set defines, fixed ones included.
    #[must_use]
    pub fn chars(&self) -> Vec<char> {
        let mut out: Vec<char> = self.walls.iter().map(|w| w.ch).collect();
        out.extend(Self::FIXED);
        out.extend(self.extra.as_ref().map(|e| e.ch));
        out.extend(self.opens.iter().map(|o| o.ch));
        out
    }
}
