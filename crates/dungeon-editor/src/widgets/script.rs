//! The script editor, shared by level events and people's talk.
//!
//! A script is a list of actions; `IF` and `ASK` hold two nested lists. The editor shows the
//! tree with move, delete and add buttons on every list.

use dungeon_core::model::{Cell, Facing, Project};
use dungeon_core::script::{Action, Cond};
use game_toolkit::prelude::egui;

use super::{drag_u8, drag_u16, id_combo, message_text, upper_text};

/// The deepest nesting that the editor lets the user create.
const MAX_DEPTH: usize = 12;

/// The action groups of the add menu, as upstream has them.
const GROUPS: [(&str, &[&str]); 3] = [
    ("Dialogue", &["SAY", "ASK", "IF", "SET", "CLEAR"]),
    (
        "Give / take",
        &["ITEM", "TAKEITEM", "KEYS", "GOLD", "PAY", "HEAL", "SHOP"],
    ),
    (
        "World",
        &["MSG", "TELE", "STAIRS", "TAKE", "OPEN", "SOUND", "WIN"],
    ),
];

/// The id lists that the action fields pick from.
pub struct Lists {
    /// Consumable ids.
    pub items: Vec<String>,
    /// Sound ids.
    pub sounds: Vec<String>,
    /// Level ids.
    pub levels: Vec<String>,
    /// Quest flags in use, in first-use order.
    pub flags: Vec<String>,
    /// The cell of the event or person, for new `TELE` and `OPEN` actions.
    pub cell: Cell,
}

impl Lists {
    /// The lists of `project`, for a script at `cell`.
    #[must_use]
    pub fn of(project: &Project, cell: Cell) -> Self {
        let mut flags: Vec<String> = Vec::new();
        project.walk_scripts(|a, _| {
            let name = match a {
                Action::Set(f) | Action::Clear(f) => Some(f),
                Action::If { cond, .. } => match cond.base().0 {
                    Cond::Flag(f) => Some(f),
                    _ => None,
                },
                _ => None,
            };
            if let Some(f) = name
                && !flags.contains(f)
            {
                flags.push(f.clone());
            }
        });

        Self {
            items: project.consumables.iter().map(|c| c.id.clone()).collect(),
            sounds: project.sounds.iter().map(|s| s.id.clone()).collect(),
            levels: project.levels.iter().map(|l| l.id.clone()).collect(),
            flags,
            cell,
        }
    }

    /// A new action of the upstream name `op`, with sensible values.
    fn default_action(&self, op: &str) -> Option<Action> {
        let item = self.items.first().cloned().unwrap_or_default();
        let flag = self
            .flags
            .first()
            .cloned()
            .unwrap_or_else(|| "MET".to_owned());
        let level = self.levels.first().cloned().unwrap_or_default();
        let sound = self
            .sounds
            .iter()
            .find(|s| *s == "PICKUP")
            .or(self.sounds.first())
            .cloned()
            .unwrap_or_default();
        let Cell { x, y } = self.cell;

        Some(match op {
            "SAY" => Action::Say("HELLO, TRAVELLER.".into()),
            "ASK" => Action::Ask {
                question: "WILL YOU HELP ME?".into(),
                yes: vec![Action::Say("THANK YOU!".into())],
                no: vec![Action::Say("PITY.".into())],
            },
            "IF" => Action::If {
                cond: Cond::Flag(flag),
                then: vec![Action::Say("GOOD TO SEE YOU AGAIN.".into())],
                otherwise: vec![],
            },
            "SET" => Action::Set(flag),
            "CLEAR" => Action::Clear(flag),
            "MSG" => Action::Msg("HELLO".into()),
            "ITEM" => Action::Item { id: item, count: 1 },
            "TAKEITEM" => Action::TakeItem { id: item, count: 1 },
            "KEYS" => Action::Keys(1),
            "GOLD" => Action::Gold(10),
            "PAY" => Action::Pay(10),
            "HEAL" => Action::Heal,
            "SHOP" => Action::Shop,
            "TELE" => Action::Tele {
                x,
                y,
                face: Facing::N,
            },
            "STAIRS" => Action::Stairs {
                level,
                x: 1,
                y: 1,
                face: Facing::S,
            },
            "TAKE" => Action::Take,
            "OPEN" => Action::Open { x, y },
            "SOUND" => Action::Sound(sound),
            "WIN" => Action::Win,
            _ => return None,
        })
    }
}

/// What a row button asks for.
#[derive(Clone, Copy)]
enum RowOp {
    /// Move the action up one place.
    Up(usize),
    /// Move the action down one place.
    Down(usize),
    /// Delete the action.
    Delete(usize),
}

/// Edit the script `actions`. `id` must be unique for this script in the window.
pub fn editor(ui: &mut egui::Ui, lists: &Lists, actions: &mut Vec<Action>, id: egui::Id) {
    list(ui, lists, actions, id, 0);
}

/// Edit one action list at nesting `depth`.
fn list(ui: &mut egui::Ui, lists: &Lists, actions: &mut Vec<Action>, id: egui::Id, depth: usize) {
    let mut op = None;
    let n = actions.len();

    for (i, action) in actions.iter_mut().enumerate() {
        let row_id = id.with(i);
        ui.horizontal(|ui| {
            if let Some(o) = row_buttons(ui, i, n) {
                op = Some(o);
            }

            ui.strong(action.name());
            fields(ui, lists, action, row_id);
        });
        nested(ui, lists, action, row_id, depth);
    }

    apply(actions, op);
    add_menu(ui, lists, actions, id);
}

/// The move and delete buttons of a row.
fn row_buttons(ui: &mut egui::Ui, i: usize, n: usize) -> Option<RowOp> {
    let mut op = None;
    if ui
        .add_enabled(i > 0, egui::Button::new("Up").small())
        .on_hover_text("Move up")
        .clicked()
    {
        op = Some(RowOp::Up(i));
    }

    if ui
        .add_enabled(i + 1 < n, egui::Button::new("Down").small())
        .on_hover_text("Move down")
        .clicked()
    {
        op = Some(RowOp::Down(i));
    }

    if ui.small_button("x").on_hover_text("Delete").clicked() {
        op = Some(RowOp::Delete(i));
    }

    op
}

/// Apply a row operation.
fn apply(actions: &mut Vec<Action>, op: Option<RowOp>) {
    match op {
        Some(RowOp::Up(i)) if i > 0 => actions.swap(i, i - 1),
        Some(RowOp::Down(i)) if i + 1 < actions.len() => actions.swap(i, i + 1),
        Some(RowOp::Delete(i)) if i < actions.len() => {
            actions.remove(i);
        }
        _ => {}
    }
}

/// The add menu of a list.
fn add_menu(ui: &mut egui::Ui, lists: &Lists, actions: &mut Vec<Action>, id: egui::Id) {
    ui.push_id(id.with("add"), |ui| {
        ui.menu_button("+ action", |ui| {
            for (group, ops) in GROUPS {
                ui.label(egui::RichText::new(group).weak());
                for &name in ops {
                    if ui.button(name).clicked() {
                        actions.extend(lists.default_action(name));
                        ui.close();
                    }
                }
            }
        });
    });
}

/// The nested lists of `IF` and `ASK`.
fn nested(ui: &mut egui::Ui, lists: &Lists, action: &mut Action, id: egui::Id, depth: usize) {
    let (a_label, a, b_label, b) = match action {
        Action::If {
            then, otherwise, ..
        } => ("then", then, "else", otherwise),
        Action::Ask { yes, no, .. } => ("yes", yes, "no", no),
        _ => return,
    };

    if depth >= MAX_DEPTH {
        ui.label("(nested too deep to edit here)");
        return;
    }

    ui.indent(id.with("nest"), |ui| {
        ui.label(egui::RichText::new(a_label).italics());
        list(ui, lists, a, id.with("a"), depth + 1);
        ui.label(egui::RichText::new(b_label).italics());
        list(ui, lists, b, id.with("b"), depth + 1);
    });
}

/// The fields of one action.
fn fields(ui: &mut egui::Ui, lists: &Lists, action: &mut Action, id: egui::Id) {
    match action {
        Action::Say(t) | Action::Msg(t) | Action::Ask { question: t, .. } => {
            message_text(ui, t, 260.0);
        }
        Action::If { cond, .. } => cond_fields(ui, lists, cond, id),
        Action::Set(f) | Action::Clear(f) => flag_field(ui, lists, f, id),
        Action::Item { id: item, count } | Action::TakeItem { id: item, count } => {
            id_combo(ui, id.with("item"), item, &lists.items);
            ui.label("×");
            drag_u8(ui, count, 1..=99);
        }
        Action::Keys(n) => {
            drag_u8(ui, n, 1..=99);
        }
        Action::Gold(n) | Action::Pay(n) => {
            drag_u16(ui, n, 1..=u16::MAX);
        }
        Action::Tele { x, y, face } => cell_fields(ui, x, y, Some(face), id),
        Action::Stairs { level, x, y, face } => {
            id_combo(ui, id.with("lvl"), level, &lists.levels);
            cell_fields(ui, x, y, Some(face), id);
        }
        Action::Open { x, y } => cell_fields(ui, x, y, None, id),
        Action::Sound(s) => {
            id_combo(ui, id.with("snd"), s, &lists.sounds);
        }
        Action::Heal | Action::Shop | Action::Take | Action::Win => {
            ui.label(egui::RichText::new(hint(action)).weak());
        }
    }
}

/// A short explanation of an action without fields.
fn hint(action: &Action) -> &'static str {
    match action {
        Action::Heal => "restore HP and MP",
        Action::Shop => "trade with this level's shop",
        Action::Take => "remove the object here for good",
        Action::Win => "the quest is won: the ending follows",
        _ => "",
    }
}

/// Column, row and an optional facing.
fn cell_fields(ui: &mut egui::Ui, x: &mut u8, y: &mut u8, face: Option<&mut Facing>, id: egui::Id) {
    ui.label("x");
    drag_u8(ui, x, 0..=255);
    ui.label("y");
    drag_u8(ui, y, 0..=255);
    if let Some(face) = face {
        egui::ComboBox::from_id_salt(id.with("face"))
            .width(40.0)
            .selected_text(format!("{face:?}"))
            .show_ui(ui, |ui| {
                for f in Facing::ALL {
                    ui.selectable_value(face, f, format!("{f:?}"));
                }
            });
    }
}

/// A quest flag name with suggestions from the flags in use.
fn flag_field(ui: &mut egui::Ui, lists: &Lists, flag: &mut String, id: egui::Id) {
    upper_text(ui, flag, 120.0);
    egui::ComboBox::from_id_salt(id.with("flags"))
        .width(20.0)
        .selected_text("")
        .show_ui(ui, |ui| {
            for f in &lists.flags {
                ui.selectable_value(flag, f.clone(), f);
            }
        });
}

/// The condition kinds of `IF`.
const COND_KINDS: [&str; 4] = ["FLAG", "ITEM", "KEYS", "GOLD"];

/// The fields of an `IF` condition: NOT, the kind and its value.
fn cond_fields(ui: &mut egui::Ui, lists: &Lists, cond: &mut Cond, id: egui::Id) {
    let (_, negated) = cond.base();
    let mut not = negated;
    ui.checkbox(&mut not, "NOT");

    let mut base = cond.base().0.clone();
    let kind = cond_kind(&base);
    let mut picked = kind;
    egui::ComboBox::from_id_salt(id.with("ck"))
        .width(60.0)
        .selected_text(kind)
        .show_ui(ui, |ui| {
            for k in COND_KINDS {
                ui.selectable_value(&mut picked, k, k);
            }
        });

    if picked != kind {
        base = default_cond(lists, picked);
    }

    match &mut base {
        Cond::Flag(f) => flag_field(ui, lists, f, id),
        Cond::Item { id: item, count } => {
            id_combo(ui, id.with("ci"), item, &lists.items);
            ui.label("≥");
            drag_u8(ui, count, 0..=255);
        }
        Cond::Keys(n) => {
            ui.label("≥");
            drag_u8(ui, n, 0..=255);
        }
        Cond::Gold(n) => {
            ui.label("≥");
            drag_u16(ui, n, 0..=u16::MAX);
        }
        Cond::Not(_) => {}
    }

    let rebuilt = if not { Cond::Not(Box::new(base)) } else { base };
    if rebuilt != *cond {
        *cond = rebuilt;
    }
}

/// The kind name of a condition without `NOT`.
fn cond_kind(c: &Cond) -> &'static str {
    match c {
        Cond::Flag(_) | Cond::Not(_) => "FLAG",
        Cond::Item { .. } => "ITEM",
        Cond::Keys(_) => "KEYS",
        Cond::Gold(_) => "GOLD",
    }
}

/// A new condition of the kind `kind`.
fn default_cond(lists: &Lists, kind: &str) -> Cond {
    match kind {
        "ITEM" => Cond::Item {
            id: lists.items.first().cloned().unwrap_or_default(),
            count: 1,
        },
        "KEYS" => Cond::Keys(1),
        "GOLD" => Cond::Gold(10),
        _ => Cond::Flag(
            lists
                .flags
                .first()
                .cloned()
                .unwrap_or_else(|| "MET".to_owned()),
        ),
    }
}
