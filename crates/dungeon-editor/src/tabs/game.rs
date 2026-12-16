//! The Game tab: the title screen, the story texts, the start, the hero, the experience
//! curve and the two spells.

use dungeon_core::model::{Facing, Pixels, SpellCost, TRANSPARENT, TitleMode};
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::widgets::pixel::{Edit, PixelUi, PreviewKind, Target};
use crate::widgets::{drag_u8, id_combo, message_text, upper_text};

/// The size of the title image in pixels: it shows over the turning view.
const IMAGE: (usize, usize) = (64, 48);

/// The size of the full-screen title picture in pixels.
const PICTURE: (usize, usize) = (128, 96);

/// The most steps of the experience curve.
const MAX_XP_STEPS: usize = 40;

/// The interface state of the Game tab.
#[derive(Default)]
pub struct GameUi {
    /// The pixel editor of the title image or picture.
    pixel: PixelUi,
    /// The experience curve as the user types it.
    xp_text: Option<String>,
    /// The user asked to play the title screen.
    pub play_title: bool,
}

/// Draw the tab.
pub fn show(ui: &mut egui::Ui, state: &mut State, gui: &mut GameUi) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.columns(2, |cols| {
            let [left, right] = cols else {
                return;
            };

            title(left, state, gui);
            left.separator();
            story(left, state);
            start(right, state);
            right.separator();
            hero(right, state);
            right.separator();
            xp_curve(right, state, gui);
            right.separator();
            spells(right, state);
        });
    });
}

/// The title screen: the mode, the palette, the view cell, and the logo, image or picture.
fn title(ui: &mut egui::Ui, state: &mut State, gui: &mut GameUi) {
    ui.heading("Title screen");
    let inner = inner_cells(&state.project);
    let pals: Vec<String> = state
        .project
        .palettes
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let t = &mut state.project.title;
    let mut changed = false;
    ui.horizontal(|ui| {
        for (m, label) in [
            (TitleMode::Logo, "Text logo"),
            (TitleMode::Image, "Image logo"),
            (TitleMode::Picture, "Full-screen picture"),
        ] {
            changed |= ui.selectable_value(&mut t.mode, m, label).changed();
        }

        if ui.button("Play the title").clicked() {
            gui.play_title = true;
        }
    });
    ensure_art(t);
    ui.horizontal(|ui| {
        ui.label("Palette");
        changed |= id_combo(ui, "title_palette", &mut t.palette, &pals);
        if t.mode != TitleMode::Picture {
            ui.label("The view turns around cell x");
            changed |= drag_u8(ui, &mut t.at.x, inner.clone()).changed();
            ui.label("y");
            changed |= drag_u8(ui, &mut t.at.y, inner.clone()).changed();
        }
    });

    if changed {
        state.commit();
    }

    match state.project.title.mode {
        TitleMode::Logo => logo(ui, state),
        TitleMode::Image | TitleMode::Picture => art(ui, state, gui),
    }
}

/// Give the title the image or picture its mode needs, if it has none yet.
fn ensure_art(t: &mut dungeon_core::model::Title) {
    match t.mode {
        TitleMode::Image if t.image.is_none() => {
            t.image = Some(Pixels::filled(IMAGE.0, IMAGE.1, TRANSPARENT));
        }
        TitleMode::Picture if t.picture.is_none() => {
            t.picture = Some(Pixels::filled(PICTURE.0, PICTURE.1, 0));
        }
        _ => {}
    }
}

/// The columns and rows inside the border wall of a map.
fn inner_cells(p: &dungeon_core::model::Project) -> std::ops::RangeInclusive<u8> {
    1..=p.limits.map_size.saturating_sub(2).max(1)
}

/// The two lines of the text logo. An empty second line removes it.
fn logo(ui: &mut egui::Ui, state: &mut State) {
    let lines = &mut state.project.text.logo;
    let mut shown = [0, 1].map(|i| lines.get(i).cloned().unwrap_or_default());
    let mut changed = false;
    egui::Grid::new("logo").num_columns(2).show(ui, |ui| {
        for (i, line) in shown.iter_mut().enumerate() {
            ui.label(format!("Logo line {}", i + 1));
            changed |= upper_text(ui, line, 120.0).changed();
            ui.end_row();
        }
    });
    ui.weak("The letters use the game's font, with a gradient, an outline and a shadow.");

    if changed {
        let [first, second] = shown;
        *lines = if second.is_empty() {
            vec![first]
        } else {
            vec![first, second]
        };
        state.touch();
    }
}

/// The pixel editor of the title image or picture.
fn art(ui: &mut egui::Ui, state: &mut State, gui: &mut GameUi) {
    let max = state.project.limits.color_max();
    let Some(palette) = state.project.palette(&state.project.title.palette).cloned() else {
        ui.label("Pick a palette for the title.");
        return;
    };

    let t = &mut state.project.title;
    let (pixels, transparent, name) = match t.mode {
        TitleMode::Image => (t.image.as_mut(), true, "title_image"),
        _ => (t.picture.as_mut(), false, "title_picture"),
    };
    let Some(pixels) = pixels else {
        return;
    };

    ui.weak(if transparent {
        "64×48, drawn over the turning view at 2×. Transparent pixels show the view."
    } else {
        "128×96, over the whole view. The text rows below it come from the Screens tab."
    });
    let target = Target {
        pixels,
        palette: &palette,
        max,
        transparent,
        preview: PreviewKind::Sprite,
        name,
    };
    match gui.pixel.show(ui, target) {
        Edit::None => {}
        Edit::Live => state.touch(),
        Edit::Done => state.commit(),
    }
}

/// The intro and the three ending pages.
fn story(ui: &mut egui::Ui, state: &mut State) {
    ui.heading("Story texts");
    let text = &mut state.project.text;
    let mut pages = [0, 1, 2].map(|i| text.ending.get(i).cloned().unwrap_or_default());
    let mut changed = false;
    egui::Grid::new("story").num_columns(2).show(ui, |ui| {
        ui.label("Intro");
        message_text(ui, &mut text.intro, 300.0);
        ui.end_row();
        for (i, page) in pages.iter_mut().enumerate() {
            ui.label(format!("Ending {}", i + 1));
            changed |= message_text(ui, page, 300.0).changed();
            ui.end_row();
        }
    });
    ui.weak("A line break is |. The ending plays when an event uses WIN.");

    if changed {
        text.ending = pages.into();
        state.touch();
    }
}

/// The start level, cell and facing.
fn start(ui: &mut egui::Ui, state: &mut State) {
    ui.heading("Start");
    let levels: Vec<String> = state.project.levels.iter().map(|l| l.id.clone()).collect();
    let inner = inner_cells(&state.project);
    let s = &mut state.project.start;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Level");
        changed |= id_combo(ui, "start_level", &mut s.level, &levels);
        ui.label("x");
        changed |= drag_u8(ui, &mut s.x, inner.clone()).changed();
        ui.label("y");
        changed |= drag_u8(ui, &mut s.y, inner.clone()).changed();
        for (f, label) in [
            (Facing::N, "north"),
            (Facing::E, "east"),
            (Facing::S, "south"),
            (Facing::W, "west"),
        ] {
            changed |= ui.radio_value(&mut s.face, f, label).changed();
        }
    });
    ui.weak("Tip: on the Levels tab, select a cell and use “Start here”.");

    if changed {
        state.commit();
    }
}

/// The hero stats and their gain per level.
fn hero(ui: &mut egui::Ui, state: &mut State) {
    ui.heading("The hero");
    let h = &mut state.project.player;
    egui::Grid::new("hero").num_columns(4).show(ui, |ui| {
        for (label, value, gain) in [
            ("HP", &mut h.hp, &mut h.per_level.hp),
            ("MP", &mut h.mp, &mut h.per_level.mp),
            ("Attack", &mut h.atk, &mut h.per_level.atk),
            ("Defence", &mut h.df, &mut h.per_level.df),
        ] {
            ui.label(label);
            drag_u8(ui, value, 1..=99);
            ui.label("+ per level");
            drag_u8(ui, gain, 0..=20);
            ui.end_row();
        }

        ui.label("Keys");
        drag_u8(ui, &mut h.keys, 0..=9);
        ui.end_row();
    });
}

/// The experience to reach level 2, 3 and so on, as a list of numbers.
fn xp_curve(ui: &mut egui::Ui, state: &mut State, gui: &mut GameUi) {
    ui.strong("Experience to reach level 2, 3, …");
    let next = &mut state.project.player.next_xp;
    let current = next
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let text = gui.xp_text.get_or_insert_with(|| current.clone());
    let r = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
    if r.lost_focus() {
        let parsed = parse_xp(text);
        if !parsed.is_empty() {
            *next = parsed;
            state.commit();
        }

        gui.xp_text = None;
    } else if !r.has_focus() {
        gui.xp_text = None;
    }

    let steps = state.project.player.next_xp.len();
    ui.weak(format!(
        "max level {} · up to {MAX_XP_STEPS} steps",
        steps.saturating_add(1)
    ));
}

/// The numbers of an experience curve: separated by commas or spaces, at most
/// [`MAX_XP_STEPS`]. Text that is not a number is skipped.
fn parse_xp(text: &str) -> Vec<u16> {
    text.split([',', ' '])
        .filter_map(|s| s.trim().parse().ok())
        .take(MAX_XP_STEPS)
        .collect()
}

/// The MP cost and strength of HEAL and FIRE.
fn spells(ui: &mut egui::Ui, state: &mut State) {
    ui.strong("Spells");
    let h = &mut state.project.player;
    egui::Grid::new("spells").num_columns(4).show(ui, |ui| {
        for t in ["", "MP cost", "base", "+ per hero level"] {
            ui.strong(t);
        }

        ui.end_row();
        spell_row(ui, "HEAL (restores HP)", &mut h.heal);
        spell_row(ui, "FIRE (double against fire-weak)", &mut h.fire);
    });
}

/// One row of the spell table.
fn spell_row(ui: &mut egui::Ui, label: &str, s: &mut SpellCost) {
    ui.label(label);
    drag_u8(ui, &mut s.mp, 0..=99);
    drag_u8(ui, &mut s.base, 0..=99);
    drag_u8(ui, &mut s.per_level, 0..=99);
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The curve parser takes commas and spaces and skips junk.
    #[test]
    fn xp_text_parses() {
        assert_eq!(parse_xp("10, 30 x 70,,100"), vec![10, 30, 70, 100]);
        assert_eq!(parse_xp(&"5,".repeat(50)).len(), MAX_XP_STEPS);
    }
}
