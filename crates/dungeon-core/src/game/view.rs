//! What the game shows: the HUD tile map and the picture under it. The logic publishes a
//! [`View`]; [`crate::render::screen`] draws it.

use crate::model::Facing;
use crate::render::Camera;
use crate::screens::{SCREEN_H, SCREEN_W};

use super::Run;

/// One HUD tile of 8 by 8 screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tile {
    /// See-through: the picture under the HUD shows.
    #[default]
    Hole,
    /// The opaque panel background.
    Bg,
    /// A character of the font on the panel background.
    Glyph(char),
    /// Frame piece 0 to 7: top-left, top, top-right, left, right, bottom-left, bottom,
    /// bottom-right.
    Frame(u8),
    /// A minimap cell.
    Mini(Mini),
}

/// What a minimap tile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mini {
    /// A visited open cell.
    Floor,
    /// A known wall.
    Wall,
    /// A known door.
    Door,
    /// A known locked door.
    Locked,
    /// Known stairs.
    Stairs,
    /// The hero, facing this way.
    Hero(Facing),
}

/// The HUD: [`SCREEN_W`] by [`SCREEN_H`] tiles, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMap {
    /// The tiles. Length `SCREEN_W * SCREEN_H`.
    pub tiles: Vec<Tile>,
}

impl Default for TileMap {
    fn default() -> Self {
        Self {
            tiles: vec![Tile::Bg; SCREEN_W * SCREEN_H],
        }
    }
}

impl TileMap {
    /// The tile at column `x`, row `y`, or `Bg` outside the screen.
    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> Tile {
        if x >= SCREEN_W {
            return Tile::Bg;
        }

        self.tiles
            .get(y * SCREEN_W + x)
            .copied()
            .unwrap_or(Tile::Bg)
    }

    /// Set the tile at column `x`, row `y`. Does nothing outside the screen.
    pub fn put(&mut self, x: usize, y: usize, tile: Tile) {
        if x < SCREEN_W
            && let Some(t) = self.tiles.get_mut(y * SCREEN_W + x)
        {
            *t = tile;
        }
    }

    /// Set `n` tiles from column `x` of row `y`.
    pub fn fill(&mut self, x: usize, y: usize, n: usize, tile: Tile) {
        for i in 0..n {
            self.put(x + i, y, tile);
        }
    }
}

/// The pose of one enemy in a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    /// Standing.
    Idle,
    /// Attacking: the strike sprite.
    Strike,
    /// Hit: a white flash.
    Flash,
}

/// The enemy group of a battle, as the picture shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineup {
    /// The monster kind id.
    pub kind: String,
    /// The pose of each enemy, or `None` when it fell. One to three entries.
    pub foes: Vec<Option<Pose>>,
    /// The enemy that the target arrow points at.
    pub arrow: Option<usize>,
}

/// What the logic waits for, as a frontend or a test sees it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Prompt {
    /// The logic runs, or a camera move or pause is in progress.
    #[default]
    Busy,
    /// The title screen waits for Ok or Start.
    Title,
    /// The hero walks around.
    Explore,
    /// The automap is open: only fresh presses count.
    Map,
    /// The hero fell: Ok continues from the save or starts again.
    Dead,
    /// A one-row menu waits for a choice.
    Menu {
        /// The entries.
        items: Vec<String>,
        /// The entry under the cursor.
        sel: usize,
    },
    /// A line of dialogue or a screen waits for Ok or Back.
    Wait,
    /// A message shows for a short time; Ok or Back skips it.
    Say,
    /// The target arrow waits for a choice.
    Target,
}

/// A picture laid over the view on the title and ending screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// The title logo text.
    Logo,
    /// The 64 by 48 title image.
    Image,
    /// The 128 by 96 title picture, in place of the view.
    Picture,
    /// The text after the ending.
    TheEnd,
}

/// A camera move from `from` to `to` over `ticks` ticks from tick `start`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// The camera at the start.
    pub from: Camera,
    /// The camera at the end.
    pub to: Camera,
    /// The tick the move started.
    pub start: u64,
    /// The length of the move in ticks. 0 means "at `to`".
    pub ticks: u64,
}

impl Motion {
    /// A camera that stays at `camera`.
    #[must_use]
    pub fn still(camera: Camera) -> Self {
        Self {
            from: camera,
            to: camera,
            start: 0,
            ticks: 0,
        }
    }

    /// The camera at tick `now`.
    #[must_use]
    pub fn at(&self, now: u64) -> Camera {
        if self.ticks == 0 {
            return self.to;
        }

        let done = now.saturating_sub(self.start).min(self.ticks);
        #[expect(
            clippy::cast_precision_loss,
            clippy::as_conversions,
            reason = "done <= ticks, a move of at most a few hundred ticks: exact in f32"
        )]
        let t = done as f32 / self.ticks as f32;
        self.from.lerp(self.to, t)
    }
}

/// Everything the screen shows at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The HUD tiles.
    pub hud: TileMap,
    /// The camera of the view.
    pub motion: Motion,
    /// The id of the palette of the view.
    pub palette: String,
    /// The enemies of a battle, drawn in front of the view.
    pub lineup: Option<Lineup>,
    /// The automap fills the view.
    pub automap: bool,
    /// A picture over the view, on the title and ending screens.
    pub overlay: Option<Overlay>,
    /// The game state, for the objects in the view and for the automap.
    pub run: Option<Run>,
    /// What the logic waits for.
    pub prompt: Prompt,
}

impl Default for View {
    fn default() -> Self {
        Self {
            hud: TileMap::default(),
            motion: Motion::still(Camera::at(1, 1, Facing::N)),
            palette: String::new(),
            lineup: None,
            automap: false,
            overlay: None,
            run: None,
            prompt: Prompt::Busy,
        }
    }
}
