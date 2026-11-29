//! The numbers of bars in the spectrum files of a remote's own themes
//! folder, made to say what their designs show.
//!
//! A design (a section with `style`) names its number of bars with `bins`,
//! and the display draws that many. Before it did, a theme was drawn whole
//! at one number, whatever each design said. A file written then is
//! corrected once, so it says what it showed: every design's number that
//! differs from the most the file names is set to that. Nothing else of
//! the file moves.
//!
//! This is the display's writing of the rule the player's Manager applies
//! to the themes a player holds (`plugin/manager/barnumbers.js`). The two
//! are held together by the same pairs of files before and after, under
//! `plugin/manager/test/fixtures/barnumbers`, which both test suites read.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The most bands a theme can be measured at.
const MOST: usize = lead::MOST_BANDS;
/// The styles the analyser draws; any other section is no design.
const STYLES: [&str; 7] = [
    "bars",
    "graph",
    "area",
    "line",
    "dots",
    "waterfall",
    "spectrogram",
];
/// The original of a corrected file, kept beside it.
const KEPT: &str = "spectrum.txt.before-bars";

/// One design's number changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub design: String,
    pub from: usize,
    pub to: usize,
}

/// A line that names a section's number: where it is, the number, and the
/// text before and after the digits.
struct Named {
    index: usize,
    value: usize,
    before: String,
    after: String,
}

struct Section {
    name: String,
    design: bool,
    bins: Vec<Named>,
}

/// A line's body and its carriage return, kept apart.
struct Line {
    body: String,
    cr: bool,
}

/// The rest of a line after `key`, optional space and an equals sign; none
/// where the line is another key's.
fn after_key<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    body.trim_start()
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')
}

fn read(text: &str) -> (Vec<Line>, Vec<Section>) {
    let lines: Vec<Line> = text
        .split('\n')
        .map(|raw| match raw.strip_suffix('\r') {
            Some(body) => Line {
                body: body.to_string(),
                cr: true,
            },
            None => Line {
                body: raw.to_string(),
                cr: false,
            },
        })
        .collect();
    let mut sections: Vec<Section> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let body = if index == 0 {
            line.body.trim_start_matches('\u{feff}')
        } else {
            line.body.as_str()
        };
        let trimmed = body.trim();
        if let Some(inner) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
            .filter(|inner| !inner.is_empty() && !inner.contains(']'))
        {
            sections.push(Section {
                name: inner.trim().to_string(),
                design: false,
                bins: Vec::new(),
            });
            continue;
        }
        let Some(section) = sections.last_mut() else {
            continue;
        };
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(value) = after_key(body, "style") {
            section.design = STYLES.contains(&value.trim().to_ascii_lowercase().as_str());
            continue;
        }
        if let Some(rest) = after_key(body, "bins") {
            let value_at = body.len() - rest.trim_start().len();
            let digits = body[value_at..]
                .chars()
                .take_while(char::is_ascii_digit)
                .count();
            if digits > 0 {
                section.bins.push(Named {
                    index,
                    value: body[value_at..value_at + digits]
                        .parse()
                        .unwrap_or(usize::MAX),
                    before: body[..value_at].to_string(),
                    after: body[value_at + digits..].to_string(),
                });
            }
        }
    }
    (lines, sections)
}

/// A section's number as the player reads it: the last one it names.
fn number_of(section: &Section) -> usize {
    section.bins.last().map_or(0, |named| named.value)
}

fn most_named(sections: &[Section]) -> usize {
    sections
        .iter()
        .filter(|s| s.name != "current")
        .map(number_of)
        .max()
        .unwrap_or(0)
        .min(MOST)
}

/// What a theme is measured at, as the player takes it from the file: the
/// most bands any section but `current` names, at most 256; 0 where none
/// names a number. Read by the tests, which hold it to the Manager's.
#[cfg(test)]
pub fn measured(text: &str) -> usize {
    most_named(&read(text).1)
}

/// The text with every design's number set to what the theme is measured
/// at, and what was changed. The same text, and nothing changed, where
/// every design says it already or none names one.
pub fn evened(text: &str) -> (String, Vec<Change>) {
    let (mut lines, sections) = read(text);
    let to = most_named(&sections);
    let mut changed = Vec::new();
    if to > 0 {
        for section in &sections {
            let from = number_of(section);
            if !section.design || section.name == "current" || from == 0 || from == to {
                continue;
            }
            for named in &section.bins {
                let line = &mut lines[named.index];
                // A byte order mark before the first line stays where it was.
                let mark = if named.index == 0 && line.body.starts_with('\u{feff}') {
                    "\u{feff}"
                } else {
                    ""
                };
                line.body = format!("{mark}{}{to}{}", named.before, named.after);
            }
            changed.push(Change {
                design: section.name.clone(),
                from,
                to,
            });
        }
    }
    if changed.is_empty() {
        return (text.to_string(), changed);
    }
    let text = lines
        .iter()
        .map(|l| {
            if l.cr {
                format!("{}\r", l.body)
            } else {
                l.body.clone()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    (text, changed)
}

/// One theme's file corrected in place: the original kept beside it the
/// first time, the new text written beside and moved over it. What was
/// changed, or the reason the file could not be read or written; a theme
/// without the file is nothing to do.
pub fn correct_file(file: &Path) -> Result<Vec<Change>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("read: {e}")),
    };
    let (next, changed) = evened(&text);
    if changed.is_empty() {
        return Ok(changed);
    }
    let write = || -> std::io::Result<()> {
        let kept = file.with_file_name(KEPT);
        if !kept.exists() {
            std::fs::write(&kept, &text)?;
        }
        let tmp = file.with_file_name("spectrum.txt.bars-tmp");
        std::fs::write(&tmp, &next)?;
        std::fs::rename(&tmp, file)
    };
    write().map_err(|e| format!("write: {e}"))?;
    Ok(changed)
}

/// What a correction of a folder did: per theme what was changed, and per
/// theme why its file could not be read or written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub themes: BTreeMap<String, Vec<Change>>,
    #[serde(default)]
    pub failed: BTreeMap<String, String>,
}

/// Every theme under a spectrum themes' folder corrected, once: where
/// `marker` is there, nothing is done and none comes back. Else each
/// folder's `spectrum.txt` is corrected and the marker written with what
/// was done. A marker that cannot be written is said in the record's
/// `failed` under an empty name: the folder is then looked through again
/// at the next start, and finds nothing left to change.
pub fn correct_once(marker: &Path, spectrum_base: &Path, at: u64) -> Option<Record> {
    if marker.exists() {
        return None;
    }
    let mut record = Record {
        version: env!("CARGO_PKG_VERSION").to_string(),
        at,
        ..Record::default()
    };
    let mut folders: Vec<String> = std::fs::read_dir(spectrum_base)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|name| !name.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    folders.sort();
    for folder in folders {
        match correct_file(&spectrum_base.join(&folder).join("spectrum.txt")) {
            Ok(changed) if changed.is_empty() => {}
            Ok(changed) => {
                record.themes.insert(folder, changed);
            }
            Err(why) => {
                record.failed.insert(folder, why);
            }
        }
    }
    let kept = || -> std::io::Result<()> {
        if let Some(parent) = marker.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = marker.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&record).unwrap_or_default())?;
        std::fs::rename(&tmp, marker)
    };
    if let Err(e) = kept() {
        record
            .failed
            .insert(String::new(), format!("the record could not be kept: {e}"));
    }
    Some(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The pairs the player's Manager holds its own writing of the rule to.
    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!(
                "../../../../plugin/manager/test/fixtures/barnumbers/",
                $name
            ))
        };
    }

    #[test]
    fn a_theme_of_the_old_kind_says_what_its_designs_show_and_nothing_else_moves() {
        let (text, changed) = evened(fixture!("mixed.before.txt"));
        assert_eq!(text, fixture!("mixed.after.txt"));
        assert_eq!(measured(fixture!("mixed.before.txt")), 256);
        let said: Vec<(&str, usize, usize)> = changed
            .iter()
            .map(|c| (c.design.as_str(), c.from, c.to))
            .collect();
        assert_eq!(
            said,
            [("bars-plain", 64, 256), ("studio", 128, 256)],
            "the design at the most, the one without a number, the classic section and [current] are left"
        );
        let (text, changed) = evened(fixture!("over.before.txt"));
        assert_eq!(text, fixture!("over.after.txt"));
        assert_eq!(
            changed.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>(),
            [(64, 256), (290, 256), (250, 256)],
            "a number above what can be measured says what is measured"
        );
        let (text, _) = evened(fixture!("below.before.txt"));
        assert_eq!(text, fixture!("below.after.txt"));
        assert_eq!(measured(fixture!("below.before.txt")), 96);
        let (text, _) = evened(fixture!("crlf.before.txt"));
        assert_eq!(
            text,
            fixture!("crlf.after.txt"),
            "the line ends and the mark at the start stay"
        );
    }

    #[test]
    fn a_file_that_says_what_it_shows_already_is_not_touched() {
        for text in [
            fixture!("same.txt"),
            fixture!("unnamed.txt"),
            fixture!("classic.txt"),
            fixture!("mixed.after.txt"),
            fixture!("over.after.txt"),
            fixture!("below.after.txt"),
            fixture!("crlf.after.txt"),
            "",
        ] {
            let (next, changed) = evened(text);
            assert_eq!(next, text);
            assert!(changed.is_empty());
        }
        assert_eq!(measured(fixture!("same.txt")), 128);
        assert_eq!(measured(fixture!("unnamed.txt")), 0, "no number named");
        assert_eq!(measured(fixture!("classic.txt")), 0);
    }

    #[test]
    fn a_folder_is_corrected_once_and_its_record_says_what_was_done() {
        let root = std::env::temp_dir().join(format!("glass-remote-bars-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let base = root.join("templates_spectrum");
        let put = |folder: &str, text: &str| {
            std::fs::create_dir_all(base.join(folder)).unwrap();
            std::fs::write(base.join(folder).join("spectrum.txt"), text).unwrap();
        };
        put("1280x720_mixed", fixture!("mixed.before.txt"));
        put("1280x720_same", fixture!("same.txt"));
        std::fs::create_dir_all(base.join("1280x720_odd").join("spectrum.txt")).unwrap();
        std::fs::create_dir_all(base.join("1280x720_empty")).unwrap();
        let marker = root.join("cache").join("bar-numbers").join("k.json");
        // The first session as a version that follows the numbers.
        let record = correct_once(&marker, &base, 7).expect("it ran");
        assert_eq!(record.themes.keys().collect::<Vec<_>>(), ["1280x720_mixed"]);
        assert_eq!(record.themes["1280x720_mixed"].len(), 2);
        assert_eq!(
            record.failed.keys().collect::<Vec<_>>(),
            ["1280x720_odd"],
            "what could not be read is said, the rest done"
        );
        let file = base.join("1280x720_mixed").join("spectrum.txt");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            fixture!("mixed.after.txt")
        );
        assert_eq!(
            std::fs::read_to_string(file.with_file_name(KEPT)).unwrap(),
            fixture!("mixed.before.txt"),
            "the original kept beside it"
        );
        assert!(!base.join("1280x720_same").join(KEPT).exists());
        let kept: Record = serde_json::from_slice(&std::fs::read(&marker).unwrap()).unwrap();
        assert_eq!(kept, record);
        // Any later session, and a theme brought in since with numbers of
        // its own: nothing is done, the numbers stand.
        put("1280x720_later", fixture!("mixed.before.txt"));
        assert_eq!(correct_once(&marker, &base, 8), None);
        assert_eq!(
            std::fs::read_to_string(base.join("1280x720_later").join("spectrum.txt")).unwrap(),
            fixture!("mixed.before.txt")
        );
        // A folder that is not there: looked through, nothing found, marked.
        let other = root.join("cache").join("bar-numbers").join("o.json");
        let none = correct_once(&other, &root.join("absent"), 9).expect("it ran");
        assert!(none.themes.is_empty() && none.failed.is_empty());
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
