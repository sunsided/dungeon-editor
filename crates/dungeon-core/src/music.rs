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
}
