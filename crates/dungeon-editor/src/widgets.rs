//! Small shared widgets.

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
    let r = ui.add(egui::TextEdit::singleline(value).desired_width(width));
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
