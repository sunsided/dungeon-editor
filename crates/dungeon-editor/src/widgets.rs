//! Small shared widgets.

pub mod pixel;
pub mod script;

use game_toolkit::prelude::egui;

/// A label with a problem count, such as `Levels (3)`.
#[must_use]
pub fn with_count(label: &str, count: usize) -> String {
    if count == 0 {
        label.to_owned()
    } else {
        format!("{label} ({count})")
    }
}

/// A combo box that picks one of `ids` into `value`. Returns whether the value changed.
pub fn id_combo(
    ui: &mut egui::Ui,
    salt: impl egui::AsIdSalt,
    value: &mut String,
    ids: &[String],
) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for id in ids {
                changed |= ui.selectable_value(value, id.clone(), id).changed();
            }
        });

    changed
}

/// A drag value for a `u8` in `range`.
pub fn drag_u8(
    ui: &mut egui::Ui,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
) -> egui::Response {
    ui.add(egui::DragValue::new(value).range(range))
}

/// A drag value for a `u16` in `range`.
pub fn drag_u16(
    ui: &mut egui::Ui,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
) -> egui::Response {
    ui.add(egui::DragValue::new(value).range(range))
}

/// A one-line text edit that keeps the text UPPERCASE, as the game font has no lowercase.
pub fn upper_text(ui: &mut egui::Ui, value: &mut String, width: f32) -> egui::Response {
    // A fixed size: in a grid, `desired_width` alone shrinks to the column of the last frame.
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    let r = ui.add_sized(size, egui::TextEdit::singleline(value));
    if r.changed() {
        *value = value.to_uppercase();
    }

    r
}

/// A multi-line text edit for a game message, where a new line is stored as `|`.
pub fn message_text(ui: &mut egui::Ui, value: &mut String, width: f32) -> egui::Response {
    let mut shown = value.replace('|', "\n");
    let r = ui.add(
        egui::TextEdit::multiline(&mut shown)
            .desired_width(width)
            .desired_rows(2),
    );
    if r.changed() {
        *value = shown.to_uppercase().replace('\n', "|");
    }

    r
}

/// An id text field that applies on focus loss. `buf` holds the text while the user types,
/// and empties whenever the field has no focus, so the field always shows `current` then.
///
/// Returns the new id when the field loses focus with a non-empty id other than `current`.
/// The caller checks that the id is free and renames the references.
pub fn id_edit(ui: &mut egui::Ui, buf: &mut Option<String>, current: &str) -> Option<String> {
    let text = buf.get_or_insert_with(|| current.to_owned());
    let r = ui.horizontal(|ui| {
        ui.label("Id");
        upper_text(ui, text, 140.0)
    });
    if !r.inner.lost_focus() {
        if !r.inner.has_focus() {
            *buf = None;
        }

        return None;
    }

    let new = buf.take().unwrap_or_default();
    (!new.is_empty() && new != current).then_some(new)
}
