//! Sound effects, instruments and songs.

use base64::Engine as _;
use serde::{Deserialize, Serialize};

/// A sound effect: a recorded or synthesised sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    /// The sound id.
    pub id: String,
    /// The priority, 0 to 15. A sound does not cut off a sound of higher priority.
    pub priority: u8,
    /// The sample rate in Hz.
    pub rate: u32,
    /// The samples: signed 8-bit mono PCM, base64 encoded.
    pub pcm: String,
    /// The synth settings that made the samples, if the synth made them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synth: Option<SoundSynth>,
}

/// The settings of the sound designer: up to [`SoundSynth::MAX_LAYERS`] synth notes,
/// mixed together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundSynth {
    /// The layers. Never empty in a sound that the designer made.
    pub layers: Vec<Layer>,
}

/// One layer of a designed sound: a note of a synth preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    /// The name of a game-toolkit synth preset, such as `C64 Bass`.
    pub preset: String,
    /// The MIDI note, 0 to 127.
    pub note: u8,
    /// When the note starts, in milliseconds from the start of the sound.
    pub delay_ms: u16,
    /// How long the note is held, in milliseconds.
    pub hold_ms: u16,
    /// How long the release tail is, in milliseconds.
    pub release_ms: u16,
    /// The loudness of the layer in percent, 0 to 100.
    pub gain: u8,
}

impl SoundSynth {
    /// The longest sound the designer makes, in milliseconds. Later parts are cut.
    pub const MAX_MS: u16 = 3000;

    /// The most layers of one sound.
    pub const MAX_LAYERS: usize = 4;
}

impl Layer {
    /// A layer with the first preset `preset` and a short high note.
    #[must_use]
    pub fn new(preset: String) -> Self {
        Self {
            preset,
            note: 72,
            delay_ms: 0,
            hold_ms: 80,
            release_ms: 200,
            gain: 100,
        }
    }
}

impl Sound {
    /// The sample rate of the upstream engine's sounds, in Hz.
    pub const UPSTREAM_RATE: u32 = 13_300;

    /// The ids of the engine sounds, in order. A project starts its sounds with these.
    pub const ENGINE_ROLES: [&'static str; 9] = [
        "STEP", "BUMP", "MENU", "HIT", "HURT", "DOOR", "PICKUP", "MAGIC", "WIN",
    ];

    /// The samples as floats in `-1.0..1.0`.
    ///
    /// # Errors
    ///
    /// Returns an error when [`Sound::pcm`] is not valid base64.
    pub fn samples(&self) -> Result<Vec<f32>, base64::DecodeError> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(&self.pcm)?;
        Ok(bytes
            .into_iter()
            .map(|b| f32::from(i8::from_ne_bytes([b])) / 128.0)
            .collect())
    }

    /// The sound as a WAV file: mono, 8-bit unsigned PCM at [`Sound::rate`].
    ///
    /// # Errors
    ///
    /// Returns an error when [`Sound::pcm`] is not valid base64.
    pub fn to_wav(&self) -> Result<Vec<u8>, base64::DecodeError> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(&self.pcm)?;
        // WAV stores 8-bit samples unsigned, centred on 128.
        let data: Vec<u8> = bytes.iter().map(|&b| b ^ 0x80).collect();
        let len = u32::try_from(data.len()).unwrap_or(u32::MAX);
        let mut out = Vec::with_capacity(data.len() + 44);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&len.saturating_add(36).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&self.rate.to_le_bytes());
        out.extend_from_slice(&self.rate.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&data);
        Ok(out)
    }

    /// Set the samples from floats. Values outside `-1.0..=1.0` are clamped, NaN becomes 0.
    pub fn set_samples(&mut self, samples: &[f32]) {
        let bytes: Vec<u8> = samples.iter().map(|&s| quantize(s)).collect();
        self.pcm = base64::engine::general_purpose::STANDARD.encode(bytes);
    }
}

/// Quantize one sample to a signed 8-bit value, stored as its byte.
fn quantize(s: f32) -> u8 {
    let s = if s.is_nan() { 0.0 } else { s.clamp(-1.0, 1.0) };
    let level = (s * 127.0).round();

    #[expect(
        clippy::cast_possible_truncation,
        clippy::as_conversions,
        reason = "level is in -127.0..=127.0 after the clamp above, so it fits in i8"
    )]
    let v = level as i8;

    v.to_ne_bytes()[0]
}

/// An instrument for the lead or bass voice of a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instrument {
    /// The instrument id.
    pub id: String,
    /// The name of a game-toolkit synth preset, such as `C64 Bass`.
    pub preset: String,
}

/// A song: two note voices, a drum pattern, and instruments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    /// The song id.
    pub id: String,
    /// The length of one tick in 60 Hz frames, 1 to 255.
    pub tempo: u8,
    /// The song loops.
    #[serde(rename = "loop")]
    pub looping: bool,
    /// The melody as `NOTE:TICKS` tokens, such as `C#4:2` or `r:4` for a rest.
    pub melody: String,
    /// The bass as `NOTE:TICKS` tokens.
    pub bass: String,
    /// The drum pattern: `k` kick, `s` snare, `h` hat, `.` rest; uppercase is accented.
    pub drums: String,
    /// The id of the lead instrument.
    pub lead: String,
    /// The id of the bass instrument.
    pub bass_inst: String,
    /// An echo of the lead.
    pub echo: bool,
}

/// The songs for the fixed game situations, by song id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub struct MusicRoles {
    /// The title screen.
    pub title: String,
    /// Battles.
    pub battle: String,
    /// Boss battles.
    pub boss: String,
    /// A won battle.
    pub victory: String,
    /// The game over screen.
    pub gameover: String,
    /// The ending.
    pub ending: String,
}

impl MusicRoles {
    /// The roles as pairs of role name and song id, to change.
    pub fn entries_mut(&mut self) -> [(&'static str, &mut String); 6] {
        [
            ("TITLE", &mut self.title),
            ("BATTLE", &mut self.battle),
            ("BOSS", &mut self.boss),
            ("VICTORY", &mut self.victory),
            ("GAMEOVER", &mut self.gameover),
            ("ENDING", &mut self.ending),
        ]
    }

    /// The roles as pairs of role name and song id.
    #[must_use]
    pub fn entries(&self) -> [(&'static str, &str); 6] {
        [
            ("TITLE", &self.title),
            ("BATTLE", &self.battle),
            ("BOSS", &self.boss),
            ("VICTORY", &self.victory),
            ("GAMEOVER", &self.gameover),
            ("ENDING", &self.ending),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples survive a set and get with 8-bit precision.
    #[test]
    fn samples_round_trip() {
        let mut s = Sound {
            id: "X".into(),
            priority: 0,
            rate: Sound::UPSTREAM_RATE,
            pcm: String::new(),
            synth: None,
        };
        s.set_samples(&[0.0, 0.5, -1.0, 2.0, f32::NAN]);
        let back = s.samples().expect("set_samples writes valid base64");

        assert_eq!(back.len(), 5);
        assert!((back[1] - 0.5).abs() < 0.01);
        assert!((back[2] + 127.0 / 128.0).abs() < 1e-6);
        assert!((back[3] - 127.0 / 128.0).abs() < 1e-6);
        assert!(back[4].abs() < 1e-6);

        let wav = s.to_wav().expect("set_samples writes valid base64");
        assert_eq!(wav.len(), 44 + 5);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav[44], 128, "silence is 128 in unsigned 8-bit WAV");
    }
}
