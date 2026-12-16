//! Plays the songs and sounds of a dungeon editor game on the game-toolkit synth.
//!
//! Songs play live: [`song`] turns a project song into a synth [`Song`] with the lead,
//! bass and echo patches and a drum lane. Sounds are 8-bit samples; the sound designer
//! mixes up to four synth notes into them with [`render_sound`]. [`Jukebox`] reacts to the
//! events of a running game, for the player and for the editor's test window.
#![forbid(unsafe_code)]

use std::io::Read as _;
use std::path::Path;

use dungeon_core::game::Event;
use dungeon_core::model::{self, Project, Sound, SoundSynth};
use dungeon_core::music::tracker;
use game_toolkit::prelude::synth::{ChannelNo, Song, SynthParams, Tempo};
use game_toolkit::prelude::{Audio, PlayOptions, Synth, SynthHandle, kira, synth};

/// The synth channel of each voice of a song.
const LEAD: ChannelNo = ChannelNo(0);
/// The synth channel of the bass.
const BASS: ChannelNo = ChannelNo(1);
/// The synth channel of the lead's echo.
const ECHO: ChannelNo = ChannelNo(2);
/// The synth channel of the drum lane. Drum hits ring out on the drum machine.
const DRUMS: ChannelNo = ChannelNo(3);

/// The volume of the echo relative to the lead.
const ECHO_VOLUME: f32 = 0.4;

/// The sample rate of the sounds that the designer makes, in Hz.
pub const DESIGN_RATE: u32 = 22_050;

/// The largest audio file that [`decode_file`] reads, in bytes.
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// The longest sound that [`decode_file`] keeps, in seconds. Longer files are cut.
const MAX_SOUND_SECS: u32 = 5;

/// The synth patch of the instrument `id`: its preset, or the default patch for an
/// unknown instrument or preset.
#[must_use]
pub fn patch(p: &Project, id: &str) -> SynthParams {
    p.instruments
        .iter()
        .find(|i| i.id == id)
        .and_then(|i| synth::preset(&i.preset))
        .unwrap_or_default()
}

/// The names of the synth presets, for the instrument and sound designer choices.
#[must_use]
pub fn preset_names() -> Vec<String> {
    synth::Preset::ALL
        .iter()
        .map(|p| p.name().to_owned())
        .collect()
}

/// The synth song of the project song `s`.
///
/// # Errors
///
/// Returns a message for a bad note, an empty song, or a lane the synth cannot read.
pub fn song(p: &Project, s: &model::Song) -> Result<Song, String> {
    let t = tracker(s)?;
    if t.rows == 0 {
        return Err(format!("{}: the song has no notes", s.id));
    }

    let lead = patch(p, &s.lead);
    let mut echo = lead.clone();
    echo.global.volume *= ECHO_VOLUME;
    let mut out = Song::new(Tempo::rows_per_minute(t.rows_per_minute))
        .patch(lead)
        .patch(patch(p, &s.bass_inst))
        .patch(echo);
    out.looped = t.looped;
    let lanes = [
        (LEAD, Some(t.lead)),
        (BASS, Some(t.bass)),
        (ECHO, t.echo),
        (DRUMS, Some(t.drums)),
    ];
    for (channel, text) in lanes {
        if let Some(text) = text.filter(|l| !l.is_empty()) {
            out = out
                .lane(channel, &text)
                .map_err(|e| format!("{}: {e}", s.id))?;
        }
    }

    Ok(out)
}

/// The peak of a designed sound after mixing its layers.
const DESIGN_PEAK: f32 = 0.9;

/// The number of samples at [`DESIGN_RATE`] in `ms` milliseconds.
fn design_samples(ms: u16) -> usize {
    usize::try_from(DESIGN_RATE * u32::from(ms) / 1000).unwrap_or(usize::MAX)
}

/// Render the sound designer's layers: mono samples at [`DESIGN_RATE`], each layer at its
/// delay and gain, scaled to a fixed peak. The sound is cut at [`SoundSynth::MAX_MS`].
#[must_use]
pub fn render_sound(s: &SoundSynth) -> Vec<f32> {
    let max = design_samples(SoundSynth::MAX_MS);
    let mut synth = Synth::new(DESIGN_RATE);
    let mut out: Vec<f32> = Vec::new();
    for l in s.layers.iter().take(SoundSynth::MAX_LAYERS) {
        let start = design_samples(l.delay_ms.min(SoundSynth::MAX_MS));
        let (hold, release) = (
            l.hold_ms.min(SoundSynth::MAX_MS),
            l.release_ms.min(SoundSynth::MAX_MS),
        );
        let params = synth::preset(&l.preset).unwrap_or_default();
        let pcm = synth.render(
            params,
            l.note.min(127),
            f32::from(hold) / 1000.0,
            f32::from(release) / 1000.0,
        );
        let end = start.saturating_add(pcm.len()).min(max);
        if end > out.len() {
            out.resize(end, 0.0);
        }

        let gain = f32::from(l.gain.min(100)) / 100.0;
        for (o, v) in out.iter_mut().skip(start).zip(&pcm) {
            *o += v * gain;
        }
    }

    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak > 1e-4 {
        for v in &mut out {
            *v *= DESIGN_PEAK / peak;
        }
    }

    out
}

/// Read an audio file (WAV, OGG, MP3 or FLAC) as mono samples and its sample rate. Stereo
/// files are mixed down; files longer than 5 seconds are cut.
///
/// # Errors
///
/// Returns a message when the file cannot be read, is larger than 32 MiB, or does not
/// decode.
pub fn decode_file(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_FILE_BYTES {
        return Err("the file is larger than 32 MiB".into());
    }

    // shortcut: kira decodes the whole file before the 5 s cut, so a long, highly
    // compressed file can use much memory; decode in parts with symphonia if that matters.
    let data = kira::sound::static_sound::StaticSoundData::from_cursor(std::io::Cursor::new(bytes))
        .map_err(|e| e.to_string())?;
    let rate = data.sample_rate.max(1);
    let max = usize::try_from(rate.saturating_mul(MAX_SOUND_SECS)).unwrap_or(usize::MAX);
    let samples = data
        .frames
        .iter()
        .take(max)
        .map(|f| f32::midpoint(f.left, f.right))
        .collect();
    Ok((samples, rate))
}

/// Play the sound `s` once.
///
/// # Errors
///
/// Returns a message when the samples are bad or the audio output refuses to play.
pub fn play_sound(audio: &mut Audio, s: &Sound) -> Result<(), String> {
    let samples = s.samples().map_err(|e| e.to_string())?;
    audio
        .play_samples(&samples, s.rate.max(1))
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Play the song `s`, looping or once.
///
/// # Errors
///
/// Returns a message for a bad song or when the audio output refuses to play.
pub fn play_song(
    audio: &mut Audio,
    p: &Project,
    s: &model::Song,
    looped: bool,
) -> Result<SynthHandle, String> {
    let song = song(p, s)?;
    let options = if looped {
        PlayOptions::looped()
    } else {
        PlayOptions::default()
    };
    audio
        .play_synth(song, options.deferred())
        .map_err(|e| e.to_string())
}

/// The song now playing.
struct Playing {
    /// The song id.
    id: String,
    /// The synth that plays it.
    handle: SynthHandle,
    /// The song that follows when this one ends, for a jingle.
    then: Option<String>,
}

/// The music and sounds of a running game.
#[derive(Default)]
pub struct Jukebox {
    /// The song now playing, if any.
    music: Option<Playing>,
    /// The last problem, for a status line. The game goes on without the sound.
    pub error: Option<String>,
}

impl Jukebox {
    /// React to one game event: play a sound, start or stop a song, or a jingle.
    pub fn event(&mut self, audio: Option<&mut Audio>, p: &Project, event: &Event) {
        let Some(audio) = audio else {
            return;
        };

        let result = match event {
            Event::Sound(id) => match p.sounds.iter().find(|s| s.id == *id) {
                Some(s) => play_sound(audio, s),
                None => Ok(()),
            },
            Event::Music(id) => self.music(audio, p, id, true, None),
            Event::Jingle { song, then } => self.music(audio, p, song, false, Some(then.clone())),
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.error = Some(e);
        }
    }

    /// Start the song after a jingle once the jingle ends. Call once per frame.
    pub fn update(&mut self, audio: Option<&mut Audio>, p: &Project) {
        let Some(audio) = audio else {
            return;
        };

        let next = self
            .music
            .as_ref()
            .filter(|m| m.handle.is_finished())
            .and_then(|m| m.then.clone());
        if let Some(id) = next
            && let Err(e) = self.music(audio, p, &id, true, None)
        {
            self.error = Some(e);
        }
    }

    /// Stop the music.
    pub fn stop(&mut self) {
        if let Some(m) = self.music.take() {
            m.handle.stop();
        }
    }

    /// Play the song `id`. A song that already loops keeps playing; an empty or unknown
    /// id stops the music.
    fn music(
        &mut self,
        audio: &mut Audio,
        p: &Project,
        id: &str,
        looped: bool,
        then: Option<String>,
    ) -> Result<(), String> {
        let same = self
            .music
            .as_ref()
            .is_some_and(|m| m.id == id && looped && m.then.is_none() && !m.handle.is_finished());
        if same {
            return Ok(());
        }

        self.stop();
        let Some(s) = p.songs.iter().find(|s| s.id == id) else {
            return Ok(());
        };

        let handle = play_song(audio, p, s, looped)?;
        self.music = Some(Playing {
            id: id.to_owned(),
            handle,
            then,
        });
        Ok(())
    }
}

impl Drop for Jukebox {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeon_core::model::Layer;

    /// The sample project.
    fn sample() -> Project {
        dungeon_core::io::import_upstream_json(include_str!("../../../tests/fixtures/default.json"))
            .expect("the sample imports")
    }

    /// Every song of the sample turns into a synth song of the same length.
    #[test]
    fn sample_songs_convert() {
        let p = sample();
        for s in &p.songs {
            let synth = song(&p, s).unwrap_or_else(|e| panic!("song {}: {e}", s.id));
            let rows = tracker(s).expect("valid song").rows;
            assert!(synth.len() >= rows, "song {}", s.id);
        }
    }

    /// Every song of the sample makes sound when rendered offline, as the game plays it.
    #[test]
    fn sample_songs_sound() {
        let p = sample();
        let mut synth = Synth::new(DESIGN_RATE);
        for s in &p.songs {
            let pcm = synth.render_song(song(&p, s).expect("valid song"), 0.1);
            let peak = pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.1, "song {} is silent", s.id);
        }
    }

    /// The designer mixes its layers at their delays, cut to the longest sound.
    #[test]
    fn designer_renders_bounded() {
        let long = |delay_ms| Layer {
            delay_ms,
            hold_ms: u16::MAX,
            release_ms: u16::MAX,
            ..Layer::new("C64 Bass".into())
        };
        let s = SoundSynth {
            layers: vec![long(0), long(2500), long(u16::MAX)],
        };
        let pcm = render_sound(&s);

        assert_eq!(pcm.len(), design_samples(SoundSynth::MAX_MS));
        assert!(pcm.iter().any(|v| v.abs() > 0.5));
        assert!(pcm.iter().all(|v| v.abs() <= DESIGN_PEAK + 1e-4));
    }

    /// The instruments of the sample name presets that the synth knows.
    #[test]
    fn sample_presets_exist() {
        let p = sample();
        for i in &p.instruments {
            assert!(
                synth::preset(&i.preset).is_some(),
                "instrument {}: preset {}",
                i.id,
                i.preset
            );
        }
    }
}
