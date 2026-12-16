//! Screen layouts: the `[explore]`, `[battle]`, `[status]`, `[ending]` and `[title]` grids.
//!
//! Each screen is a 32 by 28 grid of 8 by 8 tiles, one text line per row. The 3D view fills
//! the top 32 by 24 tiles. In the grid:
//!
//! - UPPERCASE, digits and `!'+,-./:>?` are literal text;
//! - `#` and `@` draw frames: each group must be the outline of a rectangle;
//! - `v` is the 3D view, `m` the minimap;
//! - lowercase letters are live fields (see [`FIELDS`]).
//!
//! Lines that start with `;` are comments.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::Font;

mod edit;

pub use edit::{replace_section, section_rows};

/// The width of a screen in tiles.
pub const SCREEN_W: usize = 32;
/// The height of a screen in tiles.
pub const SCREEN_H: usize = 28;
/// The width of the 3D view in tiles.
pub const VIEW_TW: usize = 32;
/// The height of the 3D view in tiles.
pub const VIEW_TH: usize = 24;
/// The screen names, in order.
pub const SCREEN_NAMES: [&str; 5] = ["explore", "battle", "status", "ending", "title"];
/// The frame characters.
pub const FRAME_CHARS: [char; 2] = ['#', '@'];

/// A live field: its letter, what it shows, and the screens it can be on (`*` for all).
#[derive(Debug, Clone, Copy)]
pub struct FieldDef {
    /// The field letter.
    pub ch: char,
    /// What the field shows.
    pub shows: &'static str,
    /// The screens it can be on, separated by spaces, or `*` for all.
    pub screens: &'static str,
}

/// All live fields.
pub const FIELDS: [FieldDef; 19] = [
    FieldDef {
        ch: 'n',
        shows: "level name",
        screens: "*",
    },
    FieldDef {
        ch: 'h',
        shows: "HP",
        screens: "explore battle status",
    },
    FieldDef {
        ch: 'p',
        shows: "MP",
        screens: "explore battle status",
    },
    FieldDef {
        ch: 'l',
        shows: "hero level",
        screens: "explore battle status ending",
    },
    FieldDef {
        ch: 'k',
        shows: "keys",
        screens: "explore status",
    },
    FieldDef {
        ch: 'i',
        shows: "consumables strip",
        screens: "explore status",
    },
    FieldDef {
        ch: 'g',
        shows: "gold",
        screens: "explore status ending",
    },
    FieldDef {
        ch: 's',
        shows: "message box",
        screens: "*",
    },
    FieldDef {
        ch: 'u',
        shows: "menu row",
        screens: "*",
    },
    FieldDef {
        ch: 'w',
        shows: "menu hint",
        screens: "*",
    },
    FieldDef {
        ch: 'e',
        shows: "enemy group",
        screens: "battle",
    },
    FieldDef {
        ch: 'x',
        shows: "experience",
        screens: "status",
    },
    FieldDef {
        ch: 'q',
        shows: "next level",
        screens: "status",
    },
    FieldDef {
        ch: 'a',
        shows: "attack",
        screens: "status",
    },
    FieldDef {
        ch: 'd',
        shows: "defence",
        screens: "status",
    },
    FieldDef {
        ch: 'r',
        shows: "weapon name",
        screens: "status",
    },
    FieldDef {
        ch: 'o',
        shows: "armour name",
        screens: "status",
    },
    FieldDef {
        ch: 'f',
        shows: "foes slain",
        screens: "ending",
    },
    FieldDef {
        ch: 't',
        shows: "steps",
        screens: "ending",
    },
];

/// The shared fields: a screen without them uses those of `[explore]`, then of `[battle]`.
pub const SHARED_FIELDS: [char; 3] = ['s', 'u', 'w'];

/// A rectangle of tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// The left column.
    pub x: usize,
    /// The top row.
    pub y: usize,
    /// The width in tiles.
    pub w: usize,
    /// The height in tiles.
    pub h: usize,
}

/// A frame: the outline of a rectangle, drawn with one frame character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// The frame character, `#` or `@`.
    pub ch: char,
    /// The outline rectangle, border included.
    pub rect: Rect,
}

/// One parsed screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// The rows, each padded to [`SCREEN_W`] characters. Always [`SCREEN_H`] rows.
    pub rows: Vec<Vec<char>>,
    /// The field rectangles by letter, shared fields included after [`Layout::parse`].
    pub fields: BTreeMap<char, Rect>,
    /// The frames, top to bottom, then left to right.
    pub frames: Vec<Frame>,
    /// The view rectangle, if the screen shows the view.
    pub view: Option<Rect>,
    /// The minimap rectangle, if the screen shows the minimap.
    pub minimap: Option<Rect>,
}

impl Screen {
    /// The character at column `x` and row `y`, or a space outside the screen.
    #[must_use]
    pub fn at(&self, x: usize, y: usize) -> char {
        self.rows
            .get(y)
            .and_then(|r| r.get(x))
            .copied()
            .unwrap_or(' ')
    }

    /// All cells that hold `ch`, row by row.
    fn cells_of(&self, ch: char) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (y, row) in self.rows.iter().enumerate() {
            for (x, &c) in row.iter().enumerate() {
                if c == ch {
                    out.push((x, y));
                }
            }
        }

        out
    }
}

/// A problem in the layouts, with the screen it is on, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError {
    /// What is wrong.
    pub msg: String,
    /// The screen name, if the problem is on one screen.
    pub screen: Option<&'static str>,
    /// The row, if the problem is on one row.
    pub row: Option<usize>,
}

/// All screens, parsed and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The screens by name.
    pub screens: BTreeMap<&'static str, Screen>,
}

impl Layout {
    /// Parse and check the screens text.
    ///
    /// # Errors
    ///
    /// Returns all problems found. A layout with problems is not usable.
    pub fn parse(text: &str) -> Result<Layout, Vec<LayoutError>> {
        let sections = split_sections(text)?;
        let mut errors = Vec::new();
        let mut screens = BTreeMap::new();

        for name in SCREEN_NAMES {
            let rows = sections.get(name).cloned().unwrap_or_default();
            screens.insert(name, analyse_screen(name, rows, &mut errors));
        }

        let mut layout = Layout { screens };
        layout.check_shared(&mut errors);

        if errors.is_empty() {
            Ok(layout)
        } else {
            Err(errors)
        }
    }

    /// The screen with the name `name`.
    #[must_use]
    pub fn screen(&self, name: &str) -> Option<&Screen> {
        self.screens.get(name)
    }

    /// The width of the message box: the narrowest `s` field of all screens.
    #[must_use]
    pub fn message_width(&self) -> usize {
        self.screens
            .values()
            .filter_map(|s| s.fields.get(&'s').map(|r| r.w))
            .min()
            .unwrap_or(28)
    }

    /// Check the view and minimap positions against `[explore]`, and fill in shared fields.
    fn check_shared(&mut self, errors: &mut Vec<LayoutError>) {
        let Some(explore) = self.screens.get("explore").cloned() else {
            return;
        };

        if explore.view.is_none() {
            errors.push(err("[explore] needs the view 'v'", Some("explore"), None));
        }

        let battle = self.screens.get("battle").cloned();
        for (&name, screen) in &mut self.screens {
            check_same_place(name, screen, &explore, errors);
            fill_shared_fields(screen, &explore, battle.as_ref());
            for f in SHARED_FIELDS {
                if !screen.fields.contains_key(&f) {
                    errors.push(err(
                        &format!("no '{f}' field in [explore] or [battle]"),
                        Some(name),
                        None,
                    ));
                }
            }
        }

        if let Some(mm) = explore.minimap
            && (mm.w > 16 || mm.h > 16)
        {
            errors.push(err("the minimap is at most 16x16", Some("explore"), None));
        }

        let msg_w = self.message_width();
        if msg_w < 22 {
            errors.push(err(
                "the message box 's' must be at least 22 wide",
                None,
                None,
            ));
        }
    }
}

/// A layout error.
fn err(msg: &str, screen: Option<&'static str>, row: Option<usize>) -> LayoutError {
    LayoutError {
        msg: msg.to_owned(),
        screen,
        row,
    }
}

/// Split the text into the rows of each section. Comments and text before the first
/// section are skipped.
fn split_sections(text: &str) -> Result<BTreeMap<&'static str, Vec<String>>, Vec<LayoutError>> {
    let mut sections: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let mut errors = Vec::new();
    let mut current: Option<&'static str> = None;

    for (i, line) in text.lines().enumerate() {
        let no = i + 1;
        if line.starts_with(';') {
            continue;
        }

        if let Some(name) = section_name(line) {
            current = start_section(name, no, &mut sections, &mut errors);
            continue;
        }

        let Some(name) = current else { continue };
        let row = line.trim_end().to_owned();
        if row.chars().count() > SCREEN_W {
            errors.push(err(
                &format!("line {no}: wider than {SCREEN_W} tiles"),
                Some(name),
                None,
            ));
        }

        sections.entry(name).or_default().push(row);
    }

    for name in SCREEN_NAMES {
        if !sections.contains_key(name) {
            errors.push(err(&format!("[{name}] is missing"), Some(name), None));
        }
    }

    if errors.is_empty() {
        Ok(sections)
    } else {
        Err(errors)
    }
}

/// The section name of a `[name]` line, or `None` for other lines.
fn section_name(line: &str) -> Option<&str> {
    let inner = line.trim_end().strip_prefix('[')?.strip_suffix(']')?;
    inner
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
        .then_some(inner)
}

/// Start the section `name` at line `no`, or record why it cannot start.
fn start_section(
    name: &str,
    no: usize,
    sections: &mut BTreeMap<&'static str, Vec<String>>,
    errors: &mut Vec<LayoutError>,
) -> Option<&'static str> {
    let Some(&known) = SCREEN_NAMES.iter().find(|&&n| n == name) else {
        errors.push(err(
            &format!("line {no}: unknown screen [{name}]"),
            None,
            None,
        ));
        return None;
    };

    if sections.contains_key(known) {
        errors.push(err(
            &format!("line {no}: [{known}] twice"),
            Some(known),
            None,
        ));
        return None;
    }

    sections.insert(known, Vec::new());
    Some(known)
}

/// Pad the rows of a section to the full screen, and find its fields, frames, view and
/// minimap.
fn analyse_screen(
    name: &'static str,
    mut rows: Vec<String>,
    errors: &mut Vec<LayoutError>,
) -> Screen {
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }

    if rows.len() > SCREEN_H {
        errors.push(err(&format!("more than {SCREEN_H} rows"), Some(name), None));
    }

    let grid: Vec<Vec<char>> = (0..SCREEN_H)
        .map(|y| {
            let mut row: Vec<char> = rows
                .get(y)
                .map(|r| r.chars().take(SCREEN_W).collect())
                .unwrap_or_default();
            row.resize(SCREEN_W, ' ');
            row
        })
        .collect();
    let mut screen = Screen {
        rows: grid,
        fields: BTreeMap::new(),
        frames: Vec::new(),
        view: None,
        minimap: None,
    };

    check_characters(name, &screen, errors);
    find_view_and_minimap(name, &mut screen, errors);
    find_fields(name, &mut screen, errors);
    for ch in FRAME_CHARS {
        screen.frames.extend(find_frames(name, &screen, ch, errors));
    }

    screen.frames.sort_by_key(|f| (f.rect.y, f.rect.x));
    screen
}

/// Report characters that are not text, a frame, the view, the minimap or a field.
fn check_characters(name: &'static str, screen: &Screen, errors: &mut Vec<LayoutError>) {
    for (y, row) in screen.rows.iter().enumerate() {
        for (x, &ch) in row.iter().enumerate() {
            let known = ch == ' '
                || FRAME_CHARS.contains(&ch)
                || ch == 'v'
                || ch == 'm'
                || FIELDS.iter().any(|f| f.ch == ch)
                || (ch != '|' && Font::can_show(ch));
            if !known {
                errors.push(err(
                    &format!("row {y} col {x}: '{ch}' is not text, a frame or a known field"),
                    Some(name),
                    Some(y),
                ));
            }
        }
    }
}

/// The bounding box of `cells`, which must not be empty.
fn bounds(cells: &[(usize, usize)]) -> Option<Rect> {
    let x0 = cells.iter().map(|c| c.0).min()?;
    let x1 = cells.iter().map(|c| c.0).max()?;
    let y0 = cells.iter().map(|c| c.1).min()?;
    let y1 = cells.iter().map(|c| c.1).max()?;

    Some(Rect {
        x: x0,
        y: y0,
        w: x1 - x0 + 1,
        h: y1 - y0 + 1,
    })
}

/// The rectangle of `cells`, and whether the cells fill it.
fn filled_rect(cells: &[(usize, usize)]) -> Option<(Rect, bool)> {
    let r = bounds(cells)?;
    Some((r, cells.len() == r.w * r.h))
}

/// Find the view and the minimap of a screen.
fn find_view_and_minimap(name: &'static str, screen: &mut Screen, errors: &mut Vec<LayoutError>) {
    let view_cells = screen.cells_of('v');
    if let Some(view) = bounds(&view_cells) {
        let full = Rect {
            x: 0,
            y: 0,
            w: VIEW_TW,
            h: VIEW_TH,
        };
        if view != full {
            errors.push(err(
                &format!("the view 'v' must fill the top {VIEW_TW}x{VIEW_TH} tiles"),
                Some(name),
                None,
            ));
        }

        screen.view = Some(view);
    }

    if let Some((mm, filled)) = filled_rect(&screen.cells_of('m')) {
        if !filled {
            errors.push(err(
                "the minimap 'm' must be one filled rectangle",
                Some(name),
                None,
            ));
        }

        screen.minimap = Some(mm);
    }
}

/// Find the live fields of a screen and check their shape.
fn find_fields(name: &'static str, screen: &mut Screen, errors: &mut Vec<LayoutError>) {
    for def in FIELDS {
        let cells = screen.cells_of(def.ch);
        let Some((rect, filled)) = filled_rect(&cells) else {
            continue;
        };
        let row = Some(rect.y);

        if def.screens != "*" && !def.screens.split(' ').any(|s| s == name) {
            let msg = format!(
                "field '{}' is not shown on this screen (only: {})",
                def.ch, def.screens
            );
            errors.push(err(&msg, Some(name), row));
        }

        if !filled {
            errors.push(err(
                &format!("field '{}' must be one filled rectangle", def.ch),
                Some(name),
                row,
            ));
        }

        let want_h = if def.ch == 's' { 2 } else { 1 };
        if rect.h != want_h {
            let rows = if want_h == 2 { "2 rows" } else { "one row" };
            errors.push(err(
                &format!("field '{}' must be {rows}", def.ch),
                Some(name),
                row,
            ));
        }

        if SHARED_FIELDS.contains(&def.ch) && !rows_hold_only(screen, def.ch, rect) {
            let msg = format!("a row holds the '{}' field and something else", def.ch);
            errors.push(err(&msg, Some(name), row));
        }

        screen.fields.insert(def.ch, rect);
    }
}

/// Whether the rows of `rect` hold only `ch`, spaces and the view.
fn rows_hold_only(screen: &Screen, ch: char, rect: Rect) -> bool {
    screen.rows[rect.y..rect.y + rect.h]
        .iter()
        .all(|row| row.iter().all(|&c| c == ch || c == ' ' || c == 'v'))
}

/// Find the frames drawn with `ch`: each 4-connected group must be the outline of a
/// rectangle.
fn find_frames(
    name: &'static str,
    screen: &Screen,
    ch: char,
    errors: &mut Vec<LayoutError>,
) -> Vec<Frame> {
    let mut left: BTreeSet<(usize, usize)> = screen.cells_of(ch).into_iter().collect();
    let mut out = Vec::new();

    while let Some(first) = left.pop_first() {
        let group = take_group(first, &mut left);
        let Some(rect) = bounds(&group) else { continue };

        if !is_outline(&group, rect) {
            let msg = format!(
                "the '{ch}' frame at {},{} is not the outline of a rectangle",
                rect.x, rect.y
            );
            errors.push(err(&msg, Some(name), Some(rect.y)));
        }

        out.push(Frame { ch, rect });
    }

    out
}

/// Remove the 4-connected group of `first` from `left` and return it.
fn take_group(first: (usize, usize), left: &mut BTreeSet<(usize, usize)>) -> Vec<(usize, usize)> {
    let mut group = vec![first];
    let mut stack = vec![first];

    while let Some((x, y)) = stack.pop() {
        let neighbours = [
            (x + 1, y),
            (x.wrapping_sub(1), y),
            (x, y + 1),
            (x, y.wrapping_sub(1)),
        ];
        for n in neighbours {
            if left.remove(&n) {
                group.push(n);
                stack.push(n);
            }
        }
    }

    group
}

/// Whether `cells` are exactly the border of `rect`, and the rectangle is at least 2 by 2.
fn is_outline(cells: &[(usize, usize)], rect: Rect) -> bool {
    if rect.w < 2 || rect.h < 2 {
        return false;
    }

    let border = 2 * rect.w + 2 * rect.h - 4;
    let set: BTreeSet<_> = cells.iter().copied().collect();
    let all_on_border = set.iter().all(|&(x, y)| {
        x == rect.x || x == rect.x + rect.w - 1 || y == rect.y || y == rect.y + rect.h - 1
    });

    all_on_border && set.len() == border
}

/// Check that the view and the minimap of `screen` are where `[explore]` has them.
fn check_same_place(
    name: &'static str,
    screen: &Screen,
    explore: &Screen,
    errors: &mut Vec<LayoutError>,
) {
    if screen.view.is_some() && screen.view != explore.view {
        errors.push(err(
            "the view must sit where it does in [explore]",
            Some(name),
            None,
        ));
    }

    if screen.minimap.is_some() && screen.minimap != explore.minimap {
        errors.push(err(
            "the minimap must sit where it does in [explore]",
            Some(name),
            None,
        ));
    }
}

/// Give `screen` the shared fields it lacks, from `[explore]`, then from `[battle]`.
fn fill_shared_fields(screen: &mut Screen, explore: &Screen, battle: Option<&Screen>) {
    for f in SHARED_FIELDS {
        if screen.fields.contains_key(&f) {
            continue;
        }

        let from = explore
            .fields
            .get(&f)
            .or_else(|| battle.and_then(|b| b.fields.get(&f)));
        if let Some(&r) = from {
            screen.fields.insert(f, r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal valid layout text with the given `[explore]` body.
    fn layout_with(explore: &str) -> String {
        let view = "v".repeat(32);
        let mut text = String::from("[explore]\n");
        for _ in 0..22 {
            text.push_str(&view);
            text.push('\n');
        }

        text.push_str(explore);
        for name in ["battle", "status", "ending", "title"] {
            text.push_str("\n[");
            text.push_str(name);
            text.push_str("]\n");
        }

        text
    }

    /// A layout with a view, a message box, a menu row and a hint parses.
    #[test]
    fn minimal_layout_parses() {
        let s = format!(
            "vv{}vv\nvv{}vv\n {}\n {}\n",
            "s".repeat(28),
            "s".repeat(28),
            "u".repeat(26),
            "w".repeat(24)
        );
        let text = layout_with(&s);
        let layout = Layout::parse(&text);

        assert!(layout.is_ok(), "{layout:?}");
        let layout = layout.expect("checked above");
        assert_eq!(layout.message_width(), 28);
        let title = layout.screen("title").expect("all screens exist");
        assert!(
            title.fields.contains_key(&'s'),
            "shared fields come from [explore]"
        );
    }

    /// A frame that is not a rectangle outline is an error.
    #[test]
    fn broken_frame_is_reported() {
        let s = format!(
            "vv{}vv\nvv{}vv\n {}\n {}\n##\n#\n",
            "s".repeat(28),
            "s".repeat(28),
            "u".repeat(26),
            "w".repeat(24)
        );
        let errors = Layout::parse(&layout_with(&s)).expect_err("the frame is broken");

        assert!(
            errors.iter().any(|e| e.msg.contains("not the outline")),
            "{errors:?}"
        );
    }
}
