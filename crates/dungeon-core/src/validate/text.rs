//! Text checks: font characters and message box fit.

use crate::model::Font;

/// The characters of `text` that the font cannot show, sorted, without repeats.
pub(super) fn missing_chars(text: &str) -> String {
    let mut bad: Vec<char> = text.chars().filter(|&c| !Font::can_show(c)).collect();
    bad.sort_unstable();
    bad.dedup();
    bad.into_iter().collect()
}

/// Whether `s` is 1 to `max` font characters, without line breaks.
pub(super) fn is_font_name(s: &str, max: usize) -> bool {
    let n = s.chars().count();
    (1..=max).contains(&n) && s.chars().all(|c| c != '|' && Font::can_show(c))
}

/// Whether `s` is an UPPERCASE word: a letter, then letters, digits or `_`.
pub(super) fn is_upper_word(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Whether `text` fits in `lines` lines of `width` characters.
///
/// A `|` forces a line break. A long segment breaks at the last space that fits, or hard at
/// the width when it has no space. This is the word wrap of the game's message box.
pub(super) fn fits(text: &str, width: usize, lines: usize) -> bool {
    wrap(text, width).len() <= lines
}

/// Wrap `text` into lines of at most `width` characters, as the message box does.
#[must_use]
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rest: Vec<char> = text.chars().collect();
    let mut out = Vec::new();

    while !rest.is_empty() {
        let seg_len = rest.iter().position(|&c| c == '|').unwrap_or(rest.len());
        let cut = break_point(&rest[..seg_len], width);
        out.push(rest[..cut].iter().collect());
        rest.drain(..cut);
        if rest.first().is_some_and(|&c| c == '|' || c == ' ') {
            rest.remove(0);
        }
    }

    out
}

/// Where a segment breaks: its end when it fits, else the last space within `width`, else
/// `width`.
fn break_point(seg: &[char], width: usize) -> usize {
    if seg.len() <= width {
        return seg.len();
    }

    (1..=width)
        .rev()
        .find(|&i| seg.get(i) == Some(&' '))
        .unwrap_or(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wrapping breaks at `|`, at spaces, and hard at the width.
    #[test]
    fn wrap_rules() {
        assert_eq!(wrap("AB|CD", 10), ["AB", "CD"]);
        assert_eq!(wrap("HELLO THERE WORLD", 11), ["HELLO THERE", "WORLD"]);
        assert_eq!(wrap("ABCDEFGH", 3), ["ABC", "DEF", "GH"]);
        assert!(fits(
            "THE WAY DOWN LIES PAST A|LOCKED DOOR IN THE SOUTH",
            28,
            2
        ));
        assert!(!fits("A|B|C", 28, 2));
    }

    /// Font names and uppercase words.
    #[test]
    fn names() {
        assert!(is_font_name("THE KEEP", 12));
        assert!(!is_font_name("the keep", 12));
        assert!(!is_font_name("", 12));
        assert!(is_upper_word("MET_GUARD2"));
        assert!(!is_upper_word("2MET"));
        assert_eq!(missing_chars("HI, you!"), "ouy");
    }
}
