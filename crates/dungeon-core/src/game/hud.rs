//! The HUD: screens from the layouts, text, live fields, the message box, the menu row and
//! the minimap. A port of the original `hud.c`.

use crate::model::{Cell, CellKind};
use crate::screens::{Rect, SCREEN_H, SCREEN_W, Screen};

use super::{Engine, Mini, Tile};

/// The rows that the view covers: blanks there are see-through.
const VIEW_ROWS: usize = 24;

/// The menu hint of the `w` field.
pub(super) const MENU_HINT: &str = "L/R CHOOSE  B OK  C BACK";

/// The tile of a blank: see-through over the view, the background below it.
fn blank_tile(y: usize) -> Tile {
    if y < VIEW_ROWS { Tile::Hole } else { Tile::Bg }
}

/// Two digits of `v`, which stops at 99.
fn two_digits(v: u8) -> String {
    format!("{:02}", v.min(99))
}

/// The frame piece for cell `(x, y)` of the outline `r`, or `None` inside it.
fn frame_piece(r: Rect, x: usize, y: usize) -> Option<u8> {
    let (x1, y1) = (r.x + r.w - 1, r.y + r.h - 1);
    let piece = match (x == r.x, x == x1, y == r.y, y == y1) {
        (true, _, true, _) => 0,
        (_, true, true, _) => 2,
        (true, _, _, true) => 5,
        (_, true, _, true) => 7,
        (_, _, true, _) => 1,
        (_, _, _, true) => 6,
        (true, ..) => 3,
        (_, true, ..) => 4,
        _ => return None,
    };

    Some(piece)
}

/// Whether `(x, y)` is strictly inside a frame of `screen`: a panel.
fn in_panel(screen: &Screen, x: usize, y: usize) -> bool {
    screen.frames.iter().any(|f| {
        x > f.rect.x && x + 1 < f.rect.x + f.rect.w && y > f.rect.y && y + 1 < f.rect.y + f.rect.h
    })
}

/// The tile that layout character `c` at `(x, y)` of `screen` draws.
fn layout_tile(screen: &Screen, x: usize, y: usize, c: char) -> Tile {
    match c {
        'v' | 'm' => Tile::Hole,
        '#' | '@' => Tile::Bg,
        ' ' if in_panel(screen, x, y) => Tile::Bg,
        c if c == ' ' || c.is_ascii_lowercase() => blank_tile(y),
        c => Tile::Glyph(c),
    }
}

/// Whether a layout row holds only text: no view, minimap or frame.
fn is_text_row(row: &[char]) -> bool {
    !row.iter().any(|c| matches!(c, 'v' | 'm' | '#' | '@'))
}

impl Engine<'_> {
    /// The rectangle of field `f` on the current screen, if the screen shows it.
    pub(super) fn fld(&self, f: char) -> Option<Rect> {
        self.layout
            .screens
            .get(self.screen)?
            .fields
            .get(&f)
            .copied()
    }

    /// Print `s` from `(x, y)` until its end or a `|`. Returns the characters printed.
    pub(super) fn print(&mut self, x: usize, y: usize, s: &str) -> usize {
        let mut n = 0;
        for c in s.chars().take_while(|&c| c != '|') {
            self.hud
                .put(x + n, y, if c == ' ' { Tile::Bg } else { Tile::Glyph(c) });
            n += 1;
        }

        n
    }

    /// Print `v` right-aligned in `digits` characters, with leading zeros.
    fn print_num(&mut self, x: usize, y: usize, v: u16, digits: usize) {
        let text = format!("{v:0digits$}");
        let start = text.len().saturating_sub(digits);
        self.print(x, y, text.get(start..).unwrap_or(""));
    }

    /// Print `v` in field `f`, right-aligned in `digits` characters, if the screen has it.
    pub(super) fn field_num(&mut self, f: char, v: u16, digits: usize) {
        if let Some(r) = self.fld(f) {
            self.print_num(r.x, r.y, v, digits);
        }
    }

    /// Print `s` in field `f`, if the screen has it.
    pub(super) fn field_text(&mut self, f: char, s: &str) {
        if let Some(r) = self.fld(f) {
            self.hud.fill(r.x, r.y, r.w, Tile::Bg);
            self.print(r.x, r.y, s);
        }
    }

    /// Blank row `y`.
    pub(super) fn clear_row(&mut self, y: usize) {
        self.hud.fill(0, y, SCREEN_W, blank_tile(y));
    }

    /// An opaque bar across row `y`: a message or a menu over the view.
    pub(super) fn panel_row(&mut self, y: usize) {
        self.hud.fill(0, y, SCREEN_W, Tile::Bg);
    }

    /// Clear the menu row and its hint.
    pub(super) fn clear_menu(&mut self) {
        for f in ['u', 'w'] {
            if let Some(r) = self.fld(f) {
                self.clear_row(r.y);
            }
        }
    }

    /// Clear the message box and the menu rows.
    pub(super) fn clear_ui(&mut self) {
        self.msg_shown = true;
        self.clear_message();
        self.clear_menu();
    }

    /// Show a message of up to two lines. A `|` breaks the line; long lines wrap at a space.
    pub(super) fn message(&mut self, text: &str) {
        let Some(r) = self.fld('s') else {
            return;
        };

        self.panel_row(r.y);
        self.panel_row(r.y + 1);
        let rest = self.print_line(r.x, r.y, r.w, text);
        if !rest.is_empty() {
            self.print_line(r.x, r.y + 1, r.w, rest);
        }

        self.msg_shown = true;
    }

    /// Print one message line of at most `w` characters; returns the rest of the text.
    fn print_line<'s>(&mut self, x: usize, y: usize, w: usize, s: &'s str) -> &'s str {
        let line_len = s.find('|').unwrap_or(s.len());
        let mut cut = line_len;
        if line_len > w {
            cut = s
                .get(..=w)
                .and_then(|head| head.rfind(' '))
                .filter(|&c| c > 0)
                .unwrap_or(w);
        }

        self.print(x, y, s.get(..cut).unwrap_or(s));
        let rest = s.get(cut..).unwrap_or("");
        rest.strip_prefix(['|', ' ']).unwrap_or(rest)
    }

    /// Clear the message box, if a message is on screen.
    pub(super) fn clear_message(&mut self) {
        if !self.msg_shown {
            return;
        }

        if let Some(r) = self.fld('s') {
            self.clear_row(r.y);
            self.clear_row(r.y + 1);
        }

        self.msg_shown = false;
    }

    /// Draw screen `name`. Other screens are drawn over the explore screen: rows equal to
    /// its rows stay as they are.
    pub(super) fn draw_screen(&mut self, name: &'static str) {
        if name != "explore" && self.screen != "explore" {
            self.draw_screen("explore");
        }

        if self.msg_shown {
            self.clear_message();
        }

        self.clear_menu();
        self.screen = name;
        self.draw_layout(name);
        self.msg_shown = false;

        let level_name = self
            .p
            .levels
            .get(self.run.level)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        self.field_text('n', &level_name);
    }

    /// Put the tiles of layout `name` that differ from the explore screen.
    fn draw_layout(&mut self, name: &str) {
        let (Some(screen), Some(base)) = (
            self.layout.screens.get(name),
            self.layout.screens.get("explore"),
        ) else {
            return;
        };
        let is_base = name == "explore";
        let mut puts = Vec::new();

        for y in 0..SCREEN_H {
            let row = screen.rows.get(y).map_or(&[][..], Vec::as_slice);
            if !is_base && base.rows.get(y).map(Vec::as_slice) == Some(row) {
                continue;
            }

            let whole = is_base || is_text_row(row);
            for x in 0..SCREEN_W {
                let c = screen.at(x, y);
                if whole || c != base.at(x, y) {
                    puts.push((x, y, layout_tile(screen, x, y, c)));
                }
            }
        }

        for f in &screen.frames {
            for y in f.rect.y..f.rect.y + f.rect.h {
                for x in f.rect.x..f.rect.x + f.rect.w {
                    if let Some(piece) = frame_piece(f.rect, x, y) {
                        puts.push((x, y, Tile::Frame(piece)));
                    }
                }
            }
        }

        for (x, y, t) in puts {
            self.hud.put(x, y, t);
        }
    }

    /// HP, MP and the hero level.
    pub(super) fn draw_status(&mut self) {
        let s = self.run.stats.clone();
        self.field_text(
            'h',
            &format!("{}/{}", two_digits(s.hp), two_digits(s.max_hp)),
        );
        self.field_text(
            'p',
            &format!("{}/{}", two_digits(s.mp), two_digits(s.max_mp)),
        );
        self.field_text('l', &two_digits(s.level));
    }

    /// The consumables strip: `POT01 ETH00 ELX00`.
    pub(super) fn draw_items(&mut self) {
        let Some(r) = self.fld('i') else {
            return;
        };

        let strip: Vec<String> = self
            .p
            .consumables
            .iter()
            .zip(&self.run.items)
            .map(|(c, &n)| format!("{}{}", c.hud, two_digits(n)))
            .collect();
        self.hud.fill(r.x, r.y, r.w, Tile::Bg);
        self.print(r.x, r.y, &strip.join(" "));
    }

    /// Keys, consumables, gold and the level name.
    pub(super) fn draw_inventory(&mut self) {
        self.field_num('k', u16::from(self.run.keys.min(9)), 1);
        self.draw_items();
        self.field_num('g', self.run.stats.gold.min(9999), 4);
        let name = self
            .p
            .levels
            .get(self.run.level)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        self.field_text('n', &name);
    }

    /// The explore screen with all its fields.
    pub(super) fn draw_explore_hud(&mut self) {
        self.draw_screen("explore");
        self.draw_status();
        self.draw_inventory();
        self.minimap_update();
    }

    /// The whole screen to background, then the explore screen.
    pub(super) fn draw_static_hud(&mut self) {
        for y in 0..SCREEN_H {
            self.clear_row(y);
        }

        self.screen = "explore";
        self.draw_explore_hud();
    }

    /// Show a one-row menu of `items` with the cursor on `sel`, and the hint.
    pub(super) fn draw_menu(&mut self, items: &[&str], sel: usize) {
        self.clear_menu();
        if let Some(r) = self.fld('w') {
            self.panel_row(r.y);
            self.print(r.x, r.y, MENU_HINT);
        }

        let Some(r) = self.fld('u') else {
            return;
        };

        self.panel_row(r.y);
        let mut x = r.x;
        for (i, item) in items.iter().enumerate() {
            self.hud
                .put(x, r.y, if i == sel { Tile::Glyph('>') } else { Tile::Bg });
            let n = self.print(x + 1, r.y, item);
            x += 2 + n;
        }
    }

    /// Redraw the minimap around the hero, if the current screen has one.
    pub(super) fn minimap_update(&mut self) {
        let Some(r) = self.layout.screens.get(self.screen).and_then(|s| s.minimap) else {
            return;
        };

        for row in 0..r.h {
            for col in 0..r.w {
                let tile = if self.map_open {
                    Tile::Hole
                } else {
                    self.minimap_tile(r, col, row)
                };
                self.hud.put(r.x + col, r.y + row, tile);
            }
        }
    }

    /// The minimap tile of column `col`, row `row` of the minimap `r`.
    fn minimap_tile(&self, r: Rect, col: usize, row: usize) -> Tile {
        let at = self.run.at;
        let wx =
            i32::from(at.x) - i32::try_from(r.w / 2).unwrap_or(0) + i32::try_from(col).unwrap_or(0);
        let wy =
            i32::from(at.y) - i32::try_from(r.h / 2).unwrap_or(0) + i32::try_from(row).unwrap_or(0);
        let (Ok(x), Ok(y)) = (u8::try_from(wx), u8::try_from(wy)) else {
            return Tile::Bg;
        };
        let cell = Cell::new(x, y);

        if cell == at {
            return Tile::Mini(Mini::Hero(self.run.face));
        }

        self.mini_of(cell).map_or(Tile::Bg, Tile::Mini)
    }

    /// What the minimap shows for `cell` of the current level, if it is known.
    pub(super) fn mini_of(&self, cell: Cell) -> Option<Mini> {
        let kind = self.cell_kind(cell)?;
        let level = self.run.level;
        if !kind.is_solid() {
            return self.run.is_visited(level, cell).then_some(Mini::Floor);
        }

        let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
            let x = u8::try_from(i32::from(cell.x) + dx);
            let y = u8::try_from(i32::from(cell.y) + dy);
            matches!((x, y), (Ok(x), Ok(y)) if self.run.is_visited(level, Cell::new(x, y)))
        });
        if !near {
            return None;
        }

        Some(match kind {
            CellKind::Door => Mini::Door,
            CellKind::Locked => Mini::Locked,
            CellKind::Stairs => Mini::Stairs,
            _ => Mini::Wall,
        })
    }
}
