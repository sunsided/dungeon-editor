//! The Sounds tab: the engine sounds and custom ones, each an 8-bit sample. A sound comes
//! from an audio file or from the sound designer, which mixes up to four synth notes.

use dungeon_audio::{DESIGN_RATE, decode_file, play_sound, preset_names, render_sound};
use dungeon_core::model::{Layer, Sound, SoundSynth, free_id};
use dungeon_core::music::note_name;
use game_toolkit::prelude::{Audio, egui};

use crate::state::State;
use crate::widgets::{drag_u8, id_edit};

/// Where the game plays each engine sound.
const WHERE: [(&str, &str); 9] = [
    ("STEP", "every step"),
    ("BUMP", "walking into walls"),
    ("MENU", "the menu cursor"),
    ("HIT", "hitting a monster"),
    ("HURT", "taking damage"),
    ("DOOR", "doors and stairs"),
    ("PICKUP", "chests, keys, potions, buying"),
    ("MAGIC", "spells and the inn"),
    ("WIN", "level up and victory"),
];

/// The interface state of the Sounds tab.
#[derive(Default)]
pub struct SoundsUi {
    /// The sound id being edited, applied when the field loses focus.
    id_edit: Option<String>,
    /// The last message for the user.
    status: Option<String>,
}

/// Draw the tab.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    sui: &mut SoundsUi,
    mut audio: Option<&mut Audio>,
) {
    egui::Panel::left("sounds_list")
        .resizable(true)
        .default_size(260.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| list(ui, state, sui));
        });
    egui::CentralPanel::default().show(ui, |ui| {
        let Some(i) = selected(state) else {
            ui.label("This game has no sounds.");
            return;
        };

        if let Some(s) = &sui.status {
            ui.label(s);
        }

        header(ui, state, sui, i, audio.as_deref_mut());
        ui.separator();
        wave(ui, state, i);
        ui.separator();
        files(ui, state, sui, i);
        ui.separator();
        designer(ui, state, i, audio);
    });
}

/// The index of the selected sound: the one named by the selection, else the first.
fn selected(state: &State) -> Option<usize> {
    let sounds = &state.project.sounds;
    let found = state
        .sel
        .id
        .as_deref()
        .and_then(|id| sounds.iter().position(|s| s.id == id));
    found.or((!sounds.is_empty()).then_some(0))
}

/// Whether the sound `id` is one the engine plays by itself.
fn is_engine(id: &str) -> bool {
    Sound::ENGINE_ROLES.contains(&id)
}

/// The sound list with add and delete.
fn list(ui: &mut egui::Ui, state: &mut State, sui: &mut SoundsUi) {
    ui.heading("Sounds");
    let sel = selected(state);
    let mut pick = None;
    for (i, s) in state.project.sounds.iter().enumerate() {
        let role = WHERE
            .iter()
            .find(|(r, _)| *r == s.id)
            .map_or("custom", |(_, w)| *w);
        if ui
            .selectable_label(sel == Some(i), format!("{}\n{role}", s.id))
            .clicked()
        {
            pick = Some(s.id.clone());
        }
    }

    if let Some(id) = pick {
        state.sel.id = Some(id);
        sui.id_edit = None;
        sui.status = None;
    }

    let p = &state.project;
    let room = p.sounds.len() < usize::from(p.limits.sfx);
    let current = sel.and_then(|i| p.sounds.get(i)).map(|s| s.id.clone());
    let custom = current.as_deref().is_some_and(|id| !is_engine(id));
    let (add, delete) = ui
        .horizontal(|ui| {
            (
                ui.add_enabled(room, egui::Button::new("New")).clicked(),
                ui.add_enabled(custom, egui::Button::new("Delete"))
                    .clicked(),
            )
        })
        .inner;
    ui.weak("The engine sounds keep their names. Scripts and items play custom sounds.");

    if add {
        add_sound(state);
        sui.id_edit = None;
    } else if let (true, Some(id)) = (delete, current) {
        delete_sound(state, sui, &id);
    }
}

/// Add a custom sound made by the designer.
fn add_sound(state: &mut State) {
    let p = &mut state.project;
    let id = free_id("SOUND", p.sounds.iter().map(|s| s.id.as_str()));
    let synth = new_synth();
    let mut s = Sound {
        id: id.clone(),
        priority: 5,
        rate: DESIGN_RATE,
        pcm: String::new(),
        synth: Some(synth),
    };
    if let Some(syn) = &s.synth {
        s.set_samples(&render_sound(syn));
    }

    p.sounds.push(s);
    state.sel.id = Some(id);
    state.commit();
}

/// Delete the custom sound `id`, unless a script or an item plays it.
fn delete_sound(state: &mut State, sui: &mut SoundsUi, id: &str) {
    let users = state.project.sound_users(id);
    if !users.is_empty() {
        sui.status = Some(format!("{id} is played by {}.", users.join(", ")));
        return;
    }

    state.project.sounds.retain(|s| s.id != id);
    state.sel.id = None;
    sui.id_edit = None;
    sui.status = None;
    state.commit();
}

/// The id, priority, length and the play button.
fn header(
    ui: &mut egui::Ui,
    state: &mut State,
    sui: &mut SoundsUi,
    i: usize,
    audio: Option<&mut Audio>,
) {
    let Some(current) = state.project.sounds.get(i).map(|s| s.id.clone()) else {
        return;
    };

    ui.horizontal(|ui| {
        if is_engine(&current) {
            ui.strong(&current);
        } else if let Some(new) = id_edit(ui, &mut sui.id_edit, &current) {
            rename(state, sui, &current, &new);
        }

        if ui.button("Play").clicked() {
            play(state, sui, i, audio);
        }
    });

    let Some(s) = state.project.sounds.get_mut(i) else {
        return;
    };

    let len = s.samples().map_or(0, |v| v.len());
    ui.horizontal(|ui| {
        ui.label("Priority");
        drag_u8(ui, &mut s.priority, 0..=15)
            .on_hover_text("a sound does not cut off one of higher priority");
        ui.label(format!("{len} samples at {} Hz", s.rate));
    });
}

/// Rename the custom sound `old` to `new`, with every script and item.
fn rename(state: &mut State, sui: &mut SoundsUi, old: &str, new: &str) {
    let taken = state.project.sounds.iter().any(|s| s.id == new);
    if taken || is_engine(new) {
        sui.status = Some(format!("{new} is already taken."));
        return;
    }

    state.project.rename_sound(old, new);
    state.sel.id = Some(new.to_owned());
    sui.status = None;
    state.commit();
}

/// Play sound `i`, or say why it cannot play.
fn play(state: &State, sui: &mut SoundsUi, i: usize, audio: Option<&mut Audio>) {
    let Some(s) = state.project.sounds.get(i) else {
        return;
    };

    sui.status = match audio {
        Some(a) => play_sound(a, s).err(),
        None => Some("No audio output.".into()),
    };
}

/// A picture of the samples: the peak of each column.
fn wave(ui: &mut egui::Ui, state: &State, i: usize) {
    let samples = state
        .project
        .sounds
        .get(i)
        .and_then(|s| s.samples().ok())
        .unwrap_or_default();
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(600.0), 80.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, egui::Color32::from_gray(20));

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "the width is 1 to 600 points after the clamp"
    )]
    let cols = rect.width().clamp(1.0, 600.0) as usize;
    let per = samples.len().div_ceil(cols).max(1);
    for (x, chunk) in samples.chunks(per).enumerate() {
        let peak = chunk.iter().fold(0.0f32, |m, v| m.max(v.abs()));

        #[expect(
            clippy::cast_precision_loss,
            clippy::as_conversions,
            reason = "x is below 600: exact in f32"
        )]
        let px = rect.left() + x as f32;
        let h = peak.min(1.0) * rect.height() / 2.0;
        painter.line_segment(
            [
                egui::pos2(px, rect.center().y - h),
                egui::pos2(px, rect.center().y + h),
            ],
            egui::Stroke::new(1.0, egui::Color32::LIGHT_GREEN),
        );
    }
}

/// Import an audio file and export a WAV file.
fn files(ui: &mut egui::Ui, state: &mut State, sui: &mut SoundsUi, i: usize) {
    ui.horizontal(|ui| {
        if ui.button("Import audio file...").clicked() {
            sui.status = import(state, i).err();
        }

        if ui.button("Export WAV...").clicked() {
            sui.status = export(state, i).err();
        }

        ui.weak("WAV, OGG, MP3 or FLAC; up to 5 seconds, mixed to mono, stored as 8-bit.");
    });
}

/// Ask for an audio file and put its samples into sound `i`.
fn import(state: &mut State, i: usize) -> Result<(), String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Audio", &["wav", "ogg", "mp3", "flac"])
        .pick_file()
    else {
        return Ok(());
    };

    let (samples, rate) =
        decode_file(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if let Some(s) = state.project.sounds.get_mut(i) {
        s.set_samples(&samples);
        s.rate = rate;
        s.synth = None;
        state.commit();
    }

    Ok(())
}

/// Ask for a file name and write sound `i` as a WAV file.
fn export(state: &State, i: usize) -> Result<(), String> {
    let Some(s) = state.project.sounds.get(i) else {
        return Ok(());
    };
    let Some(path) = rfd::FileDialog::new()
        .add_filter("WAV audio", &["wav"])
        .set_file_name(format!("{}.wav", s.id))
        .save_file()
    else {
        return Ok(());
    };

    let wav = s.to_wav().map_err(|e| e.to_string())?;
    std::fs::write(&path, wav).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

/// Designer settings with one layer of the first preset.
fn new_synth() -> SoundSynth {
    let preset = preset_names().first().cloned().unwrap_or_default();
    SoundSynth {
        layers: vec![Layer::new(preset)],
    }
}

/// The sound designer: up to four layers, each a note of a synth preset. A change renders
/// the sound again and plays it.
fn designer(ui: &mut egui::Ui, state: &mut State, i: usize, audio: Option<&mut Audio>) {
    ui.strong("Sound designer");
    let Some(s) = state.project.sounds.get_mut(i) else {
        return;
    };

    let Some(syn) = s.synth.as_mut() else {
        ui.weak("This sound comes from a file.");
        if ui.button("Make it with the synth").clicked() {
            s.synth = Some(new_synth());
            render(state, i, audio);
        }

        return;
    };

    let mut changed = false;
    let mut remove = None;
    let many = syn.layers.len() > 1;
    for (li, layer) in syn.layers.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("Layer {}", li + 1));
            if many && ui.small_button("Remove").clicked() {
                remove = Some(li);
            }
        });
        changed |= layer_fields(ui, layer, li);
    }

    if let Some(li) = remove {
        syn.layers.remove(li);
        changed = true;
    }

    if syn.layers.len() < SoundSynth::MAX_LAYERS && ui.button("Add layer").clicked() {
        let last = syn.layers.last().cloned();
        syn.layers
            .push(last.unwrap_or_else(|| Layer::new(String::new())));
        changed = true;
    }

    if changed {
        render(state, i, audio);
    }
}

/// The fields of designer layer `li`. Returns whether one changed.
fn layer_fields(ui: &mut egui::Ui, l: &mut Layer, li: usize) -> bool {
    let presets = preset_names();
    let max = SoundSynth::MAX_MS;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        changed |= crate::widgets::id_combo(ui, ("layer_preset", li), &mut l.preset, &presets);
        ui.label("note");
        changed |= done(&ui.add(egui::DragValue::new(&mut l.note).range(0..=127)));
        ui.label(note_name(l.note.min(127)));
        for (label, v) in [
            ("delay ms", &mut l.delay_ms),
            ("hold ms", &mut l.hold_ms),
            ("release ms", &mut l.release_ms),
        ] {
            ui.label(label);
            changed |= done(&ui.add(egui::DragValue::new(v).range(0..=max)));
        }

        ui.label("gain %");
        changed |= done(&ui.add(egui::DragValue::new(&mut l.gain).range(0..=100)));
    });
    changed
}

/// Whether a drag value finished a change: the drag ended or the typed value was applied.
fn done(r: &egui::Response) -> bool {
    r.drag_stopped() || (r.changed() && !r.dragged())
}

/// Render sound `i` from its designer settings, then play it.
fn render(state: &mut State, i: usize, audio: Option<&mut Audio>) {
    let Some(s) = state.project.sounds.get_mut(i) else {
        return;
    };
    let Some(syn) = s.synth.clone() else {
        return;
    };

    s.set_samples(&render_sound(&syn));
    s.rate = DESIGN_RATE;
    if let Some(a) = audio
        && let Err(e) = play_sound(a, s)
    {
        state.status = Some(e);
    }

    state.commit();
}
