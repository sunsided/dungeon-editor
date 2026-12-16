//! The Music tab: songs with a lead, a bass, an echo of the lead and a drum pattern, the
//! songs of the fixed game situations, and the instruments. Songs play on the synth.

use dungeon_audio::{play_song, preset_names};
use dungeon_core::model::{Instrument, Project, Song, free_id};
use dungeon_core::music::{self, MAX_DRUM_STEPS, Slot, parse_voice, timeline, voice_ticks};
use game_toolkit::prelude::{Audio, SynthHandle, egui};

use crate::state::State;
use crate::widgets::{drag_u8, id_combo, id_edit};

/// What the game plays each music role for.
const ROLE_DOC: [(&str, &str); 6] = [
    ("TITLE", "title screen"),
    ("BATTLE", "battles"),
    ("BOSS", "boss battles"),
    ("VICTORY", "victory jingle"),
    ("GAMEOVER", "defeat"),
    ("ENDING", "the ending"),
];

/// The note lengths that a click on the roll can add, in ticks.
const LENGTHS: [u8; 8] = [1, 2, 3, 4, 6, 8, 12, 16];

/// The width of one tick on the roll, in points.
const TICK_W: f32 = 8.0;

/// The height of one semitone on the roll, in points.
const ROW_H: f32 = 6.0;

/// The interface state of the Music tab.
pub struct MusicUi {
    /// The song id being edited, applied when the field loses focus.
    id_edit: Option<String>,
    /// The instrument being renamed, and the text typed so far.
    inst_edit: Option<(usize, Option<String>)>,
    /// The roll edits the bass, not the melody.
    bass: bool,
    /// The length of a note that a click on the roll adds, in ticks.
    len: u8,
    /// The song or instrument test that plays now.
    playing: Option<SynthHandle>,
    /// The last message for the user.
    status: Option<String>,
}

impl Default for MusicUi {
    fn default() -> Self {
        Self {
            id_edit: None,
            inst_edit: None,
            bass: false,
            len: 2,
            playing: None,
            status: None,
        }
    }
}

/// Draw the tab.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    mui: &mut MusicUi,
    mut audio: Option<&mut Audio>,
) {
    egui::Panel::left("music_list")
        .resizable(true)
        .default_size(300.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                songs(ui, state, mui);
                ui.separator();
                roles(ui, state);
                ui.separator();
                instruments(ui, state, mui, audio.as_deref_mut());
            });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        let Some(i) = selected(state) else {
            ui.label("This game has no songs.");
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(s) = &mui.status {
                ui.label(s);
            }

            transport(ui, state, mui, i, audio);
            ui.separator();
            arrangement(ui, state, i);
            ui.separator();
            roll(ui, state, mui, i);
            voices(ui, state, i);
        });
    });
}

/// The index of the selected song: the one named by the selection, else the first.
fn selected(state: &State) -> Option<usize> {
    let songs = &state.project.songs;
    let found = state
        .sel
        .id
        .as_deref()
        .and_then(|id| songs.iter().position(|s| s.id == id));
    found.or((!songs.is_empty()).then_some(0))
}

/// The ids of all songs and of all instruments.
fn ids(p: &Project) -> (Vec<String>, Vec<String>) {
    let songs = p.songs.iter().map(|s| s.id.clone()).collect();
    let insts = p.instruments.iter().map(|i| i.id.clone()).collect();
    (songs, insts)
}

/// The song list with new, copy and delete.
fn songs(ui: &mut egui::Ui, state: &mut State, mui: &mut MusicUi) {
    ui.heading("Songs");
    let sel = selected(state);
    let mut pick = None;
    for (i, s) in state.project.songs.iter().enumerate() {
        let users = state.project.song_users(&s.id).join(", ");
        let sub = if users.is_empty() {
            "unused".to_owned()
        } else {
            users
        };
        if ui
            .selectable_label(sel == Some(i), format!("{}\n{sub}", s.id))
            .clicked()
        {
            pick = Some(s.id.clone());
        }
    }

    if let Some(id) = pick {
        state.sel.id = Some(id);
        mui.id_edit = None;
        mui.status = None;
    }

    let room = state.project.songs.len() < usize::from(state.project.limits.songs);
    let (new, copy, delete) = ui
        .horizontal(|ui| {
            (
                ui.add_enabled(room, egui::Button::new("New")).clicked(),
                ui.add_enabled(room && sel.is_some(), egui::Button::new("Copy"))
                    .clicked(),
                ui.add_enabled(sel.is_some(), egui::Button::new("Delete"))
                    .clicked(),
            )
        })
        .inner;
    song_change(state, mui, sel, new, copy, delete);
}

/// Add, copy or delete a song.
fn song_change(
    state: &mut State,
    mui: &mut MusicUi,
    sel: Option<usize>,
    new: bool,
    copy: bool,
    delete: bool,
) {
    let p = &mut state.project;
    let current = sel.and_then(|i| p.songs.get(i)).cloned();
    let added = match (new, copy, current.as_ref()) {
        (true, _, _) => Some(new_song(p)),
        (_, true, Some(s)) => Some(Song {
            id: free_id(&s.id, p.songs.iter().map(|x| x.id.as_str())),
            ..s.clone()
        }),
        _ => None,
    };
    if let Some(s) = added {
        state.sel.id = Some(s.id.clone());
        p.songs.push(s);
        mui.id_edit = None;
        state.commit();
        return;
    }

    if let (true, Some(s)) = (delete, current) {
        let users = p.song_users(&s.id);
        if users.is_empty() {
            p.songs.retain(|x| x.id != s.id);
            state.sel.id = None;
            mui.id_edit = None;
            state.commit();
        } else {
            mui.status = Some(format!("{} plays in {}.", s.id, users.join(", ")));
        }
    }
}

/// A new song with the defaults of the original editor.
fn new_song(p: &Project) -> Song {
    let first = p
        .instruments
        .first()
        .map(|i| i.id.clone())
        .unwrap_or_default();
    let second = p
        .instruments
        .get(1)
        .map_or_else(|| first.clone(), |i| i.id.clone());
    Song {
        id: free_id("SONG", p.songs.iter().map(|s| s.id.as_str())),
        tempo: 8,
        looping: true,
        melody: "C4:4 E4:4 G4:4 C5:4".into(),
        bass: "C3:8 G3:8".into(),
        drums: "k...h...s...h...".into(),
        lead: first,
        bass_inst: second,
        echo: true,
    }
}

/// The songs of the fixed game situations.
fn roles(ui: &mut egui::Ui, state: &mut State) {
    ui.strong("Songs the game plays");
    let (song_ids, _) = ids(&state.project);
    let mut changed = false;
    egui::Grid::new("music_roles")
        .num_columns(2)
        .show(ui, |ui| {
            for (role, slot) in state.project.music.entries_mut() {
                let doc = ROLE_DOC
                    .iter()
                    .find(|(r, _)| *r == role)
                    .map_or(role, |(_, d)| *d);
                ui.label(doc);
                changed |= id_combo(ui, ("role", role), slot, &song_ids);
                ui.end_row();
            }
        });
    ui.weak("Each level picks its own song on the Levels tab.");

    if changed {
        state.commit();
    }
}

/// The instruments: a name and a synth preset each, with add, delete and a test note.
fn instruments(
    ui: &mut egui::Ui,
    state: &mut State,
    mui: &mut MusicUi,
    mut audio: Option<&mut Audio>,
) {
    ui.strong("Instruments");
    let presets = preset_names();
    let mut delete = None;
    for i in 0..state.project.instruments.len() {
        ui.horizontal(|ui| {
            instrument_name(ui, state, mui, i);
            if let Some(inst) = state.project.instruments.get_mut(i)
                && id_combo(ui, ("preset", i), &mut inst.preset, &presets)
            {
                state.commit();
            }

            if ui.small_button("Test").clicked() {
                test_instrument(state, mui, i, audio.as_deref_mut());
            }

            if ui.small_button("x").clicked() {
                delete = Some(i);
            }
        });
    }

    if ui.button("Add instrument").clicked() {
        let p = &mut state.project;
        let id = free_id("INST", p.instruments.iter().map(|x| x.id.as_str()));
        p.instruments.push(Instrument {
            id,
            preset: presets.first().cloned().unwrap_or_default(),
        });
        state.commit();
    }

    if let Some(i) = delete {
        delete_instrument(state, mui, i);
    }
}

/// The name field of instrument `i`. A rename reaches every song.
fn instrument_name(ui: &mut egui::Ui, state: &mut State, mui: &mut MusicUi, i: usize) {
    let Some(current) = state.project.instruments.get(i).map(|x| x.id.clone()) else {
        return;
    };

    let mut buf = match mui.inst_edit.take() {
        Some((at, b)) if at == i => b,
        other => {
            mui.inst_edit = other;
            None
        }
    };
    let new = id_edit(ui, &mut buf, &current);
    if buf.is_some() {
        mui.inst_edit = Some((i, buf));
    }

    let Some(new) = new else {
        return;
    };

    if state.project.instruments.iter().any(|x| x.id == new) {
        mui.status = Some(format!("{new} is already taken."));
        return;
    }

    state.project.rename_instrument(&current, &new);
    state.commit();
}

/// Delete instrument `i`, unless a song uses it.
fn delete_instrument(state: &mut State, mui: &mut MusicUi, i: usize) {
    let Some(id) = state.project.instruments.get(i).map(|x| x.id.clone()) else {
        return;
    };

    let users = state.project.instrument_users(&id);
    if users.is_empty() {
        state.project.instruments.remove(i);
        mui.inst_edit = None;
        state.commit();
    } else {
        mui.status = Some(format!("{id} plays in {}.", users.join(", ")));
    }
}

/// Play a short phrase on instrument `i`.
fn test_instrument(state: &State, mui: &mut MusicUi, i: usize, audio: Option<&mut Audio>) {
    let Some(inst) = state.project.instruments.get(i) else {
        return;
    };

    let test = Song {
        id: "TEST".into(),
        tempo: 6,
        looping: false,
        melody: "C4:4 E4:4 G4:4 C5:12".into(),
        bass: String::new(),
        drums: String::new(),
        lead: inst.id.clone(),
        bass_inst: inst.id.clone(),
        echo: false,
    };
    play(state, mui, &test, audio);
}

/// Play `song` once or looping, as the song says, after stopping what plays now.
fn play(state: &State, mui: &mut MusicUi, song: &Song, audio: Option<&mut Audio>) {
    stop(mui);
    let Some(audio) = audio else {
        mui.status = Some("No audio output.".into());
        return;
    };

    match play_song(audio, &state.project, song, song.looping) {
        Ok(h) => {
            mui.playing = Some(h);
            mui.status = None;
        }
        Err(e) => mui.status = Some(e),
    }
}

/// Stop the song or test that plays.
fn stop(mui: &mut MusicUi) {
    if let Some(h) = mui.playing.take() {
        h.stop();
    }
}

/// Play and stop, the id, the tempo, the loop and the length of song `i`.
fn transport(
    ui: &mut egui::Ui,
    state: &mut State,
    mui: &mut MusicUi,
    i: usize,
    audio: Option<&mut Audio>,
) {
    let Some(current) = state.project.songs.get(i).cloned() else {
        return;
    };

    ui.horizontal(|ui| {
        if ui.button("Play").clicked() {
            play(state, mui, &current, audio);
        }

        if ui.button("Stop").clicked() {
            stop(mui);
        }

        if let Some(new) = id_edit(ui, &mut mui.id_edit, &current.id) {
            rename(state, mui, &current.id, &new);
        }
    });

    let Some(s) = state.project.songs.get_mut(i) else {
        return;
    };

    let (tm, tb) = (voice_ticks(&s.melody), voice_ticks(&s.bass));
    let secs = f64::from(tm.max(tb)) * f64::from(s.tempo) / 60.0;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Frames per tick");
        changed |= drag_u8(ui, &mut s.tempo, 1..=255).changed();
        changed |= ui.checkbox(&mut s.looping, "loops").changed();
        ui.weak(format!("{secs:.1} s · melody {tm} / bass {tb} ticks"));
        if s.looping && tm != tb && ui.small_button("Pad the shorter voice").clicked() {
            let voice = if tm > tb { &mut s.bass } else { &mut s.melody };
            let mut gap = tm.abs_diff(tb);
            while gap > 0 {
                let n = gap.min(255);
                *voice = format!("{voice} r:{n}");
                gap -= n;
            }

            changed = true;
        }
    });

    if changed {
        state.touch();
    }
}

/// Rename the song `old` to `new`, with every level and music role.
fn rename(state: &mut State, mui: &mut MusicUi, old: &str, new: &str) {
    if state.project.songs.iter().any(|s| s.id == new) {
        mui.status = Some(format!("{new} is already taken."));
        return;
    }

    state.project.rename_song(old, new);
    state.sel.id = Some(new.to_owned());
    mui.status = None;
    state.commit();
}

/// The instruments, the echo and the drum pattern of song `i`.
fn arrangement(ui: &mut egui::Ui, state: &mut State, i: usize) {
    let (_, insts) = ids(&state.project);
    let Some(s) = state.project.songs.get_mut(i) else {
        return;
    };

    let mut changed = false;
    egui::Grid::new("arrangement")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Lead instrument");
            changed |= id_combo(ui, "lead_inst", &mut s.lead, &insts);
            ui.end_row();
            ui.label("Bass instrument");
            changed |= id_combo(ui, "bass_inst", &mut s.bass_inst, &insts);
            ui.end_row();
            ui.label("Echo");
            changed |= ui
                .checkbox(&mut s.echo, "a softer copy of the lead, 10 frames late")
                .changed();
            ui.end_row();
            ui.label("Drums");
            let r = ui.add(
                egui::TextEdit::singleline(&mut s.drums)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(260.0),
            );
            if r.changed() {
                s.drums = clean_drums(&s.drums);
                changed = true;
            }

            ui.end_row();
        });
    ui.weak(
        "Drums: one step per tick, repeating. k kick, s snare, h hat, . rest; empty = no drums.",
    );

    if changed {
        state.touch();
    }
}

/// A drum pattern as the game takes it: `k`, `s`, `h` and `.`, at most
/// [`MAX_DRUM_STEPS`] steps.
fn clean_drums(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if "ksh.".contains(c) { c } else { '.' })
        .take(MAX_DRUM_STEPS)
        .collect()
}

/// The piano roll of song `i`: both voices, the edited one bright. A click adds a note of
/// the chosen length, or removes the note under the pointer.
fn roll(ui: &mut egui::Ui, state: &mut State, mui: &mut MusicUi, i: usize) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut mui.bass, false, "Edit melody");
        ui.selectable_value(&mut mui.bass, true, "Edit bass");
        ui.label("Click adds a note of");
        for n in LENGTHS {
            ui.selectable_value(&mut mui.len, n, n.to_string());
        }

        ui.label("ticks; click a note to remove it.");
    });
    let Some(s) = state.project.songs.get(i) else {
        return;
    };

    let lanes =
        [&s.melody, &s.bass].map(|v| parse_voice(v).map(|n| timeline(&n)).unwrap_or_default());
    let (low, high) = pitch_range(&lanes);
    let ticks = lanes.iter().map(Vec::len).max().unwrap_or(0) + 16;
    let click = egui::ScrollArea::horizontal()
        .id_salt("roll")
        .show(ui, |ui| {
            draw_roll(ui, &lanes, usize::from(mui.bass), ticks, (low, high))
        })
        .inner;
    let Some((tick, pitch)) = click else {
        return;
    };

    let Some(s) = state.project.songs.get_mut(i) else {
        return;
    };

    let voice = if mui.bass { &mut s.bass } else { &mut s.melody };
    match music::roll_click(voice, tick, pitch, mui.len) {
        Ok(v) => {
            *voice = v;
            state.commit();
        }
        Err(e) => mui.status = Some(e),
    }
}

/// The lowest and highest pitch the roll shows: the notes of both voices with some room,
/// at least two octaves.
fn pitch_range(lanes: &[Vec<Slot>; 2]) -> (u8, u8) {
    let pitches = lanes.iter().flatten().filter_map(|s| match s {
        Slot::Start(p) => Some(*p),
        _ => None,
    });
    let (lo, hi) = pitches.fold((u8::MAX, 0), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let (lo, hi) = if lo > hi {
        (48, 72)
    } else {
        (lo.saturating_sub(3), hi.saturating_add(3).min(127))
    };
    let hi = hi.max(lo.saturating_add(24)).min(127);
    (lo, hi)
}

/// Draw the roll and give the tick and pitch of a click, if any.
fn draw_roll(
    ui: &mut egui::Ui,
    lanes: &[Vec<Slot>; 2],
    edited: usize,
    ticks: usize,
    (low, high): (u8, u8),
) -> Option<(usize, u8)> {
    let rows = f32::from(high - low + 1);

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "ticks stay below MAX_ROLL_TICKS + 16: exact in f32"
    )]
    let width = ticks as f32 * TICK_W;
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(width, rows * ROW_H), egui::Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, egui::Color32::from_gray(18));
    let y_of = |p: u8| rect.bottom() - f32::from(p - low + 1) * ROW_H;
    for p in low..=high {
        if p % 12 == 0 {
            painter.hline(
                rect.x_range(),
                y_of(p) + ROW_H,
                egui::Stroke::new(1.0, egui::Color32::from_gray(50)),
            );
        }
    }

    let colors = [
        egui::Color32::from_rgb(240, 160, 60),
        egui::Color32::from_rgb(90, 160, 240),
    ];
    for (v, lane) in lanes.iter().enumerate() {
        let c = if v == edited {
            colors[v]
        } else {
            colors[v].gamma_multiply(0.35)
        };
        for (start, pitch, len) in notes_of(lane) {
            #[expect(
                clippy::cast_precision_loss,
                clippy::as_conversions,
                reason = "ticks stay below 2^24: exact in f32"
            )]
            let (x, w) = (rect.left() + start as f32 * TICK_W, len as f32 * TICK_W);
            let r = egui::Rect::from_min_size(
                egui::pos2(x, y_of(pitch)),
                egui::vec2(w - 1.0, ROW_H - 1.0),
            );
            painter.rect_filled(r, 1.0, c);
        }
    }

    let pos = resp.interact_pointer_pos().filter(|_| resp.clicked())?;

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::as_conversions,
        reason = "pos is inside rect, so both offsets are positive and below the roll size"
    )]
    let (tick, row) = (
        ((pos.x - rect.left()) / TICK_W) as usize,
        ((rect.bottom() - pos.y) / ROW_H) as u8,
    );
    Some((tick, low.saturating_add(row).min(high)))
}

/// The notes of a lane as start tick, pitch and length in ticks.
fn notes_of(lane: &[Slot]) -> Vec<(usize, u8, usize)> {
    let mut out: Vec<(usize, u8, usize)> = Vec::new();
    for (t, slot) in lane.iter().enumerate() {
        match slot {
            Slot::Start(p) => out.push((t, *p, 1)),
            Slot::Hold => {
                if let Some(n) = out.last_mut().filter(|n| n.0 + n.2 == t) {
                    n.2 += 1;
                }
            }
            Slot::Rest => {}
        }
    }

    out
}

/// The text of both voices, with the first error and transpose buttons.
fn voices(ui: &mut egui::Ui, state: &mut State, i: usize) {
    let Some(s) = state.project.songs.get_mut(i) else {
        return;
    };

    let mut changed = false;
    for (label, voice) in [("Melody (lead)", &mut s.melody), ("Bass", &mut s.bass)] {
        ui.horizontal(|ui| {
            ui.strong(label);
            ui.label("transpose");
            for d in [-12i8, -1, 1, 12] {
                if ui.small_button(format!("{d:+}")).clicked()
                    && let Ok(v) = music::transpose(voice, d)
                {
                    *voice = v;
                    changed = true;
                }
            }
        });
        let r = ui.add(
            egui::TextEdit::multiline(voice)
                .font(egui::TextStyle::Monospace)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        changed |= r.changed();
        if let Err(e) = parse_voice(voice) {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }
    }

    ui.weak("Notes are NAME+octave:ticks, e.g. C4:2, F#3:4, Bb4:8; r:4 is a rest; | is only for reading.");
    if changed {
        state.touch();
    }
}
