//! Core of the dungeon editor and player.
//!
//! This crate has no GPU or window code. It holds:
//!
//! - [`model`]: the project (levels, texture sets, monsters, items, music, look).
//! - [`script`]: the event and talk script language.
//! - [`io`]: NOVA load and save, and the import of upstream JSON projects.
//! - [`validate`]: the checks that the editor shows in its problem bar.
//! - [`reach`]: cell passability, reachability and paths, on `heuristic-search`.
//! - [`game`]: the game logic, a port of the original engine, driven by [`game::Session`].
//! - [`generate`]: level generation with `amaze`.
//! - [`render`]: the first-person view, a software raycaster.
//! - [`paint`]: pixel art tools, transforms and RGBA conversion.
//! - [`screens`]: the screen layout grids.
//! - [`music`]: song note notation.
//! - [`undo`]: snapshot undo and redo.
//!
//! ```mermaid
//! graph LR
//!   io --> model
//!   validate --> model
//!   validate --> reach
//!   reach --> model
//!   generate --> model
//!   model --> script
//! ```
#![forbid(unsafe_code)]

pub mod game;
pub mod generate;
pub mod io;
pub mod model;
pub mod music;
pub mod paint;
pub mod reach;
pub mod render;
pub mod screens;
pub mod script;
pub mod undo;
pub mod validate;
