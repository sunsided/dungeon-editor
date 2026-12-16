//! Read and replace the rows of one screen in the screens text, for the editor.

use super::section_name;

/// The rows of section `name` in the screens text: comment lines are dropped, trailing
/// blanks and trailing empty rows are removed. Empty if the section is missing.
#[must_use]
pub fn section_rows(text: &str, name: &str) -> Vec<String> {
    let mut rows = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if let Some(n) = section_name(line) {
            inside = n == name;
            continue;
        }

        if inside && !line.starts_with(';') {
            rows.push(line.trim_end().to_owned());
        }
    }

    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }

    rows
}

/// `text` with the rows of section `name` replaced by the lines of `rows`.
///
/// The text before the first section, the other sections and the comment lines directly
/// above the next section stay. The other comment lines of the section go. A missing
/// section is added at the end.
#[must_use]
pub fn replace_section(text: &str, name: &str, rows: &str) -> String {
    let mut body: Vec<&str> = rows.lines().map(str::trim_end).collect();
    while body.last().is_some_and(|r| r.is_empty()) {
        body.pop();
    }

    let mut out: Vec<&str> = Vec::new();
    let mut skipping = false;
    let mut found = false;
    let mut comments: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(n) = section_name(line) {
            if skipping {
                out.push("");
                out.append(&mut comments);
            }

            skipping = n == name;
            found |= skipping;
            out.push(line);
            if skipping {
                out.extend(&body);
            }
        } else if !skipping {
            out.push(line);
        } else if line.starts_with(';') {
            comments.push(line);
        } else {
            comments.clear();
        }
    }

    if !found {
        let header = format!("[{name}]");
        return join_with(&out, &header, &body);
    }

    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// The lines `out`, then a new section `header` with `body`.
fn join_with(out: &[&str], header: &str, body: &[&str]) -> String {
    let mut s = out.join("\n");
    if !s.is_empty() {
        s.push_str("\n\n");
    }

    s.push_str(header);
    for row in body {
        s.push('\n');
        s.push_str(row);
    }

    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small screens text with a header comment and two sections.
    const TEXT: &str = "; head\n[explore]\nAB\n; inner\nCD\n\n; about battle\n[battle]\nEF\n";

    /// A section reads without comments and trailing empty rows.
    #[test]
    fn reads_section() {
        assert_eq!(section_rows(TEXT, "explore"), ["AB", "CD"]);
        assert_eq!(section_rows(TEXT, "battle"), ["EF"]);
        assert_eq!(section_rows(TEXT, "status"), Vec::<String>::new());
    }

    /// Writing back the unchanged rows of a screen of the sample keeps every layout.
    #[test]
    fn sample_rewrite_keeps_layouts() {
        let p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        let before = super::super::Layout::parse(&p.screens);
        assert!(before.is_ok(), "the sample layouts parse");
        for name in super::super::SCREEN_NAMES {
            let rows = section_rows(&p.screens, name).join("\n");
            let after = replace_section(&p.screens, name, &rows);
            assert_eq!(super::super::Layout::parse(&after), before, "screen {name}");
        }
    }

    /// Writing the same text again changes nothing, so the editor keeps its focused buffer
    /// across frames, also with trailing blanks and empty rows.
    #[test]
    fn replace_is_idempotent() {
        let p = crate::io::import_upstream_json(include_str!(
            "../../../../tests/fixtures/default.json"
        ))
        .expect("the sample imports");
        for name in super::super::SCREEN_NAMES {
            let buf = format!("{}  \n\n \n", section_rows(&p.screens, name).join("\n"));
            let once = replace_section(&p.screens, name, &buf);
            assert_eq!(replace_section(&once, name, &buf), once, "screen {name}");
        }
    }

    /// Replacing a section keeps the head, the other section and its comment.
    #[test]
    fn replaces_section() {
        let s = replace_section(TEXT, "explore", "XY  \n\nZ\n\n");
        assert_eq!(
            s,
            "; head\n[explore]\nXY\n\nZ\n\n; about battle\n[battle]\nEF\n"
        );
        assert_eq!(section_rows(&s, "explore"), ["XY", "", "Z"]);

        let s = replace_section(TEXT, "battle", "GH");
        assert_eq!(section_rows(&s, "battle"), ["GH"]);
        assert_eq!(section_rows(&s, "explore"), ["AB", "CD"]);

        let s = replace_section(TEXT, "status", "IJ");
        assert_eq!(section_rows(&s, "status"), ["IJ"]);
        assert_eq!(section_rows(&s, "battle"), ["EF"]);
    }
}
