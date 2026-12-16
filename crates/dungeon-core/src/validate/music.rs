//! Checks of songs, instruments and music roles.

use super::content::unique;
use super::{Checker, Loc, Tab};
use crate::model::Song;
use crate::music::{is_valid_drums, parse_voice, voice_ticks};

/// Run all music checks.
pub(super) fn check(c: &mut Checker<'_>) {
    let p = c.p;
    let max = p.limits.songs;
    let music = || Loc::tab(Tab::Music);

    let count_ok = (1..=usize::from(max)).contains(&p.songs.len());
    c.need(
        count_ok && unique(p.songs.iter().map(|s| s.id.as_str())),
        music,
        || format!("1 to {max} songs with unique names"),
    );
    c.need(
        unique(p.instruments.iter().map(|i| i.id.as_str())),
        music,
        || "instrument names must be unique".to_owned(),
    );

    for (role, song) in p.music.entries() {
        c.need(p.songs.iter().any(|s| s.id == song), music, || {
            format!("pick a song for {role}")
        });
    }

    for song in &p.songs {
        check_song(c, song);
    }
}

/// Check one song: tempo, voices, loop lengths, drums and instruments.
fn check_song(c: &mut Checker<'_>, s: &Song) {
    let p = c.p;
    let w = format!("song {}", s.id);
    let loc = || Loc::item(Tab::Music, &s.id);

    c.need(s.tempo >= 1, loc, || {
        format!("{w}: tempo 1-255 frames per tick")
    });
    for voice in [&s.melody, &s.bass] {
        if let Err(e) = parse_voice(voice) {
            c.err(loc(), format!("{w}: {e}"));
        }
    }

    let (tm, tb) = (voice_ticks(&s.melody), voice_ticks(&s.bass));
    c.need(!s.looping || tm == tb, loc, || {
        format!("{w}: a looping song needs both voices the same length ({tm} vs {tb} ticks)")
    });
    c.need(is_valid_drums(&s.drums), loc, || {
        format!(
            "{w}: drums are a pattern of k (kick) s (snare) h (hat) and . (rest), up to 32 steps"
        )
    });
    let has = |id: &str| p.instruments.iter().any(|i| i.id == id);
    c.need(has(&s.lead) && has(&s.bass_inst), loc, || {
        format!("{w}: pick the lead and bass instruments")
    });
}

#[cfg(test)]
mod tests {
    use super::super::tests::{has, sample};
    use super::super::validate;

    /// A bad note and a loop with uneven voices are reported.
    #[test]
    fn song_problems() {
        let mut p = sample();
        p.songs[0].melody.push_str(" Q4:2");
        p.songs[1].looping = true;
        p.songs[1].bass.push_str(" C3:1");
        let d = validate(&p);

        assert!(has(&d, "bad note 'Q4:2'"));
        assert!(has(&d, "the same length"));
    }
}
