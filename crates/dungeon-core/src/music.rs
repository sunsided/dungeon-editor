//! Song notation: voices as `NOTE:TICKS` tokens and drum patterns.
//!
//! A voice is a list of tokens separated by spaces or `|`. A token is a note name and a
//! length in ticks, such as `C#4:2`, `Bb3:4` or `r:4` for a rest. Octave 4 holds middle C
//! (MIDI 60).

/// One note or rest of a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// The MIDI note number, or `None` for a rest.
    pub pitch: Option<u8>,
    /// The length in ticks, 1 to 255.
    pub ticks: u8,
}

/// The maximum number of drum steps in a pattern.
pub const MAX_DRUM_STEPS: usize = 32;

/// Parse a voice.
///
/// # Errors
///
/// Returns a message that names the first bad token.
pub fn parse_voice(text: &str) -> Result<Vec<Note>, String> {
    tokens(text).map(parse_token).collect()
}

/// The tokens of a voice.
fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == '|' || c.is_whitespace())
        .filter(|t| !t.is_empty())
}

/// Parse one `NOTE:TICKS` token.
fn parse_token(tok: &str) -> Result<Note, String> {
    let Some((name, ticks)) = tok.split_once(':') else {
        return Err(format!(
            "bad note '{tok}' (use NOTE:TICKS, e.g. C#4:2 or r:4)"
        ));
    };

    let ticks = ticks
        .parse::<u8>()
        .ok()
        .filter(|&t| t >= 1)
        .ok_or_else(|| format!("'{tok}': ticks 1-255"))?;
    if name == "r" {
        return Ok(Note { pitch: None, ticks });
    }

    let pitch = parse_note(name).ok_or_else(|| format!("bad note '{tok}'"))?;
    Ok(Note {
        pitch: Some(pitch),
        ticks,
    })
}

/// The MIDI number of a note name such as `C4`, `F#3` or `Bb5`.
///
/// Returns `None` for a bad name or a note outside MIDI 0 to 127.
#[must_use]
pub fn parse_note(name: &str) -> Option<u8> {
    let mut chars = name.chars();
    let base: i32 = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let accidentals = rest.chars().take_while(|&c| c == '#' || c == 'b');
    let shift: i32 = accidentals
        .clone()
        .map(|c| if c == '#' { 1 } else { -1 })
        .sum();
    let octave: i32 = rest.get(accidentals.count()..)?.parse().ok()?;

    u8::try_from(12 * (octave + 1) + base + shift)
        .ok()
        .filter(|&m| m <= 127)
}

/// The name of a MIDI note, with sharps, such as `C#4`.
#[must_use]
pub fn note_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(midi / 12) - 1;
    format!("{}{octave}", NAMES[usize::from(midi % 12)])
}

/// The total length of a voice in ticks. Bad tokens count as 0.
#[must_use]
pub fn voice_ticks(text: &str) -> u32 {
    tokens(text)
        .filter_map(|t| parse_token(t).ok())
        .map(|n| u32::from(n.ticks))
        .sum()
}

/// Whether `pattern` is a valid drum pattern: empty, or 1 to [`MAX_DRUM_STEPS`] of
/// `k s h K S H .`.
#[must_use]
pub fn is_valid_drums(pattern: &str) -> bool {
    pattern.is_empty()
        || (pattern.len() <= MAX_DRUM_STEPS && pattern.chars().all(|c| "kshKSH.".contains(c)))
}

/// The longest voice that the roll edits, in ticks.
pub const MAX_ROLL_TICKS: usize = 4096;

/// One tick of a voice on the roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Silence.
    Rest,
    /// A note starts with this MIDI pitch.
    Start(u8),
    /// The note before goes on.
    Hold,
}

/// The tick-by-tick form of `notes`.
#[must_use]
pub fn timeline(notes: &[Note]) -> Vec<Slot> {
    let mut out = Vec::new();
    for n in notes {
        let first = n.pitch.map_or(Slot::Rest, Slot::Start);
        let rest = if n.pitch.is_some() {
            Slot::Hold
        } else {
            Slot::Rest
        };
        out.push(first);
        out.extend(std::iter::repeat_n(rest, usize::from(n.ticks) - 1));
    }

    out
}

/// The voice text of `slots`: rests merge, notes longer than 255 ticks split, and a bar
/// line `|` follows every 16 ticks.
#[must_use]
pub fn voice_text(slots: &[Slot]) -> String {
    let mut notes: Vec<Note> = Vec::new();
    for slot in slots {
        let last = notes.last_mut().filter(|n| n.ticks < u8::MAX);
        match (*slot, last) {
            (Slot::Start(p), _) => notes.push(Note {
                pitch: Some(p),
                ticks: 1,
            }),
            (Slot::Hold, Some(n)) if n.pitch.is_some() => n.ticks += 1,
            (Slot::Rest, Some(n)) if n.pitch.is_none() => n.ticks += 1,
            (Slot::Hold, None) => {
                let pitch = notes.last().and_then(|n| n.pitch);
                notes.push(Note { pitch, ticks: 1 });
            }
            _ => notes.push(Note {
                pitch: None,
                ticks: 1,
            }),
        }
    }

    let mut out: Vec<String> = Vec::new();
    let mut at = 0u32;
    for n in notes {
        if at > 0 && at.is_multiple_of(16) {
            out.push("|".to_owned());
        }

        let name = n.pitch.map_or_else(|| "r".to_owned(), note_name);
        out.push(format!("{name}:{}", n.ticks));
        at += u32::from(n.ticks);
    }

    out.join(" ")
}

/// Click the roll at `tick` and `pitch`: remove the note that sounds there, or else put a
/// note of `len` ticks there over whatever was there. The voice grows with rests as needed,
/// up to [`MAX_ROLL_TICKS`].
///
/// # Errors
///
/// Returns the message of the first bad token of `text`.
pub fn roll_click(text: &str, tick: usize, pitch: u8, len: u8) -> Result<String, String> {
    let mut slots = timeline(&parse_voice(text)?);
    if let Some(start) =
        note_at(&slots, tick).filter(|&s| slots.get(s) == Some(&Slot::Start(pitch)))
    {
        clear_note(&mut slots, start);
        return Ok(voice_text(&slots));
    }

    let end = (tick + usize::from(len.max(1))).min(MAX_ROLL_TICKS);
    if tick >= end {
        return Ok(text.to_owned());
    }

    if slots.len() < end {
        slots.resize(end, Slot::Rest);
    }

    // A note cut by the new one keeps the part before it; the part after it starts again.
    if slots.get(end) == Some(&Slot::Hold) {
        let resumed = note_at(&slots, end).and_then(|s| match slots.get(s) {
            Some(Slot::Start(p)) => Some(*p),
            _ => None,
        });
        if let (Some(p), Some(slot)) = (resumed, slots.get_mut(end)) {
            *slot = Slot::Start(p);
        }
    }

    if let Some(first) = slots.get_mut(tick) {
        *first = Slot::Start(pitch);
    }

    for slot in slots.iter_mut().take(end).skip(tick + 1) {
        *slot = Slot::Hold;
    }

    Ok(voice_text(&slots))
}

/// The tick where the note that sounds at `tick` starts, if a note sounds there.
fn note_at(slots: &[Slot], tick: usize) -> Option<usize> {
    let mut i = tick;
    loop {
        match slots.get(i)? {
            Slot::Start(_) => return Some(i),
            Slot::Rest => return None,
            Slot::Hold => i = i.checked_sub(1)?,
        }
    }
}

/// Turn the note that starts at `start` into a rest.
fn clear_note(slots: &mut [Slot], start: usize) {
    for (i, slot) in slots.iter_mut().enumerate().skip(start) {
        if i > start && *slot != Slot::Hold {
            break;
        }

        *slot = Slot::Rest;
    }
}

/// Move every note of `text` by `semitones`. Notes that would leave MIDI 0 to 127 stay.
///
/// # Errors
///
/// Returns the message of the first bad token of `text`.
pub fn transpose(text: &str, semitones: i8) -> Result<String, String> {
    let mut slots = timeline(&parse_voice(text)?);
    for slot in &mut slots {
        if let Slot::Start(p) = slot
            && let Some(q) = p.checked_add_signed(semitones).filter(|&q| q <= 127)
        {
            *p = q;
        }
    }

    Ok(voice_text(&slots))
}

/// The delay of the lead's echo in 60 Hz frames, as in the original engine.
pub const ECHO_FRAMES: u32 = 10;

/// A song in tracker notation: one row per tick, one lane per voice.
///
/// Each lane is a list of cells separated by spaces: a note name such as `C#4` starts a
/// note, `.` holds, `-` releases, and `k`, `s` and `h` hit a drum. The first note of a
/// lane carries `@n`, the index of its patch: 0 lead, 1 bass, 2 echo.
#[derive(Debug, Clone, PartialEq)]
pub struct Tracker {
    /// The tick rate in rows per minute.
    pub rows_per_minute: f32,
    /// The song loops.
    pub looped: bool,
    /// The lead lane, on patch 0.
    pub lead: String,
    /// The bass lane, on patch 1.
    pub bass: String,
    /// The echo of the lead on patch 2, if the song has an echo.
    pub echo: Option<String>,
    /// The drum lane, empty for a song without drums.
    pub drums: String,
    /// The number of rows of one pass.
    pub rows: usize,
}

/// The tracker form of `song`.
///
/// # Errors
///
/// Returns the message of the first bad note token.
pub fn tracker(song: &crate::model::Song) -> Result<Tracker, String> {
    let lead = cells(&parse_voice(&song.melody)?);
    let bass = cells(&parse_voice(&song.bass)?);
    let rows = lead.len().max(bass.len());
    let tempo = u32::from(song.tempo.max(1));
    let echo = song
        .echo
        .then(|| echo_cells(&lead, rows, tempo, song.looping));
    let drums = drum_cells(&song.drums, rows);

    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "tempo is 1 to 255: exact in f32"
    )]
    let rows_per_minute = 3600.0 / tempo as f32;

    Ok(Tracker {
        rows_per_minute,
        looped: song.looping,
        lead: lane(&lead, 0),
        bass: lane(&bass, 1),
        echo: echo.map(|e| lane(&e, 2)),
        drums: drums.join(" "),
        rows,
    })
}

/// One cell per tick of `notes`: the note or a release, then holds.
fn cells(notes: &[Note]) -> Vec<String> {
    let mut out = Vec::new();
    for n in notes {
        out.push(n.pitch.map_or_else(|| "-".to_owned(), note_name));
        out.extend(std::iter::repeat_n(
            ".".to_owned(),
            usize::from(n.ticks) - 1,
        ));
    }

    out
}

/// The echo of the lead: [`ECHO_FRAMES`] late, rounded to whole ticks. A looping song
/// wraps the end of the lead to the start, so a pass keeps its length.
fn echo_cells(lead: &[String], rows: usize, tempo: u32, looped: bool) -> Vec<String> {
    let delay = usize::try_from(((ECHO_FRAMES + tempo / 2) / tempo).max(1)).unwrap_or(1);
    let mut full = lead.to_vec();
    full.resize(rows, ".".to_owned());
    if looped {
        full.rotate_right(delay.min(rows));
        full
    } else {
        let mut out = vec![".".to_owned(); delay];
        out.extend(full);
        out
    }
}

/// The drum pattern repeated over `rows` ticks, one step per tick. Upstream plays accents
/// (uppercase) like the plain hits.
fn drum_cells(pattern: &str, rows: usize) -> Vec<String> {
    let steps: Vec<char> = pattern.chars().map(|c| c.to_ascii_lowercase()).collect();
    if steps.is_empty() {
        return Vec::new();
    }

    steps
        .iter()
        .cycle()
        .take(rows)
        .map(char::to_string)
        .collect()
}

/// The lane text of `cells`, with the patch `patch` on the first note.
fn lane(cells: &[String], patch: u8) -> String {
    let first = cells.iter().position(|c| c != "." && c != "-");
    cells
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if Some(i) == first {
                format!("{c}@{patch}")
            } else {
                c.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Note names map to MIDI numbers, and back.
    #[test]
    fn note_names() {
        assert_eq!(parse_note("C4"), Some(60));
        assert_eq!(parse_note("A4"), Some(69));
        assert_eq!(parse_note("C#4"), Some(61));
        assert_eq!(parse_note("Bb3"), Some(58));
        assert_eq!(parse_note("H4"), None);
        assert_eq!(parse_note("C"), None);
        assert_eq!(note_name(61), "C#4");
    }

    /// A voice parses to notes and rests, and bad tokens are errors.
    #[test]
    fn voices() {
        let v = parse_voice("A4:4 r:2 | C5:2").expect("valid voice");

        assert_eq!(v.len(), 3);
        assert_eq!(
            v[1],
            Note {
                pitch: None,
                ticks: 2
            }
        );
        assert_eq!(voice_ticks("A4:4 r:2 | C5:2"), 8);
        assert!(parse_voice("A4").is_err());
        assert!(parse_voice("A4:0").is_err());
        assert!(is_valid_drums("k..sh"));
        assert!(!is_valid_drums("kx"));
    }

    /// A song turns into one cell per tick, with the patch on the first note, a looped
    /// echo of the same length, and drums cycled over the song.
    #[test]
    fn tracker_lanes() {
        let song = crate::model::Song {
            id: "S".into(),
            tempo: 5,
            looping: true,
            melody: "r:1 C4:2 D4:1".into(),
            bass: "C2:6".into(),
            drums: "kH".into(),
            lead: "L".into(),
            bass_inst: "B".into(),
            echo: true,
        };
        let t = tracker(&song).expect("valid song");

        assert_eq!(t.rows, 6);
        assert_eq!(t.lead, "- C4@0 . D4");
        assert_eq!(t.bass, "C2@1 . . . . .");
        assert_eq!(t.echo.as_deref(), Some(". . - C4@2 . D4"));
        assert_eq!(t.drums, "k h k h k h");
        assert!((t.rows_per_minute - 720.0).abs() < 1e-3);
    }

    /// A roll click adds a note over rests and cut notes, and a second click removes it.
    #[test]
    fn roll_edits() {
        let added = roll_click("C4:4", 2, 64, 3).expect("valid voice");
        assert_eq!(added, "C4:2 E4:3");
        let back = roll_click(&added, 3, 64, 3).expect("valid voice");
        assert_eq!(back, "C4:2 r:3");
        assert_eq!(
            roll_click("C4:8", 2, 64, 2).expect("valid"),
            "C4:2 E4:2 C4:4"
        );
        assert_eq!(
            transpose("C4:2 r:1 B4:1", 12).expect("valid"),
            "C5:2 r:1 B5:1"
        );
        assert_eq!(
            voice_text(&timeline(&parse_voice("C4:20").expect("valid"))),
            "C4:20"
        );
    }
}
