//! Units on import (0.12.1 `import-units.js`, shell core; 0.10 BK.8): every file brought into a drawing follows one rule:
//!
//!   1. the file states its length unit → it is used, and said (never asked);
//!   2. it does not, and this file was answered before → the answer is used, said as remembered;
//!   3. it does not, and was never answered → **ask before anything is placed**; the answer is remembered for that file.
//!
//! Never a silent guess. A file is the same file when its name, size and last-modified time agree (a path that knows only
//! the name matches any file of that name, newest answer first); the store keeps the 300 most recent files and is shared by
//! every app (one `cc-import-units` map in the reference). This module is pure: the window passes a [`Store`] it keeps in
//! the settings file (or the browser's storage), the window asks the question, and [`decide`] says whether to.

use std::collections::BTreeMap;

/// The choices the reference offers when nothing narrows them (ids of its unit table).
pub const CHOICES: [&str; 6] = ["mm", "cm", "m", "in", "ft", "usft"];
/// The most recent files kept.
pub const MAX_FILES: usize = 300;
/// Millimetres in one unit: the reference's `MM_PER` (the US survey foot is 1200/3937 m).
pub const MM_PER: [(&str, f64); 6] =
    [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("in", 25.4), ("ft", 304.8), ("usft", 1_200_000.0 / 3937.0)];

/// `isUnit`: a lower-case id the table can carry.
pub fn is_unit(u: &str) -> bool {
    let mut it = u.chars();
    matches!(it.next(), Some(c) if c.is_ascii_lowercase())
        && u.len() <= 16
        && it.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && *c != '|').collect::<String>().trim().to_lowercase().chars().take(200).collect()
}

fn num(v: Option<f64>) -> String {
    match v.filter(|x| x.is_finite() && *x >= 0.0) {
        Some(x) => format!("{}", x.round() as i64),
        None => String::new(),
    }
}

/// `fileKey(file)`: `name|size|lastModified` in lower case, from a name + size + time; a name alone gives `name||`.
pub fn file_key(name: &str, size: Option<f64>, modified: Option<f64>) -> String {
    let n = clean(name);
    if n.is_empty() {
        return String::new();
    }
    format!("{n}|{}|{}", num(size), num(modified))
}

/// A name-only key (`name||`).
pub fn name_only(key: &str) -> String {
    let mut it = key.split('|');
    format!("{}||", it.next().unwrap_or(""))
}

/// One kept answer: the unit and when it was given (ms).
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub unit: String,
    pub at: f64,
}

/// The kept answers, keyed by [`file_key`] (the reference's JSON map). The window keeps it with its settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    pub map: BTreeMap<String, Answer>,
}

impl Store {
    /// `recall(storage, file)`: the answer for this file, else the newest answer for a file of the same name when only the
    /// name is known or the full key has none.
    pub fn recall(&self, key: &str) -> Option<&str> {
        if key.is_empty() {
            return None;
        }
        if key == name_only(key) {
            return self
                .map
                .iter()
                .filter(|(k, _)| name_only(k) == key)
                .max_by(|a, b| a.1.at.total_cmp(&b.1.at))
                .map(|(_, v)| v.unit.as_str());
        }
        self.map.get(key).or_else(|| self.map.get(&name_only(key))).map(|a| a.unit.as_str())
    }

    /// `remember(storage, file, unit, now)`; refuses a bad key or unit and keeps the newest [`MAX_FILES`].
    pub fn remember(&mut self, key: &str, unit: &str, now: f64) -> bool {
        if key.is_empty() || !is_unit(unit) {
            return false;
        }
        self.map.insert(key.to_string(), Answer { unit: unit.to_string(), at: now });
        while self.map.len() > MAX_FILES {
            let oldest = self.map.iter().min_by(|a, b| a.1.at.total_cmp(&b.1.at)).map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                self.map.remove(&k);
            } else {
                break;
            }
        }
        true
    }

    /// `forget(storage, file | null)`: one file (all of a name when only the name is known), or every answer.
    pub fn forget(&mut self, key: Option<&str>) {
        let Some(key) = key else {
            self.map.clear();
            return;
        };
        if key.is_empty() {
            return;
        }
        if key == name_only(key) {
            self.map.retain(|k, _| name_only(k) != key);
        } else {
            self.map.remove(key);
        }
    }
}

/// What [`decide`] says to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Stated,
    Remembered,
    Ask,
}

/// `decide({ file, stated, storage, again })`: a stated unit wins; else a remembered one; else ask. `again` = ask even
/// when the file was answered before.
pub fn decide<'a>(key: &str, stated: Option<&'a str>, store: &'a Store, again: bool) -> (How, Option<&'a str>) {
    if let Some(u) = stated.filter(|u| is_unit(u)) {
        return (How::Stated, Some(u));
    }
    if !again && let Some(u) = store.recall(key) {
        return (How::Remembered, Some(u));
    }
    (How::Ask, None)
}

const WORDS: [(&str, &str); 26] = [
    ("millimeters", "mm"),
    ("millimetres", "mm"),
    ("millimeter", "mm"),
    ("millimetre", "mm"),
    ("centimeters", "cm"),
    ("centimetres", "cm"),
    ("meter", "m"),
    ("meters", "m"),
    ("metre", "m"),
    ("metres", "m"),
    ("international feet", "ft"),
    ("us survey feet", "usft"),
    ("us survey foot", "usft"),
    ("inches", "in"),
    ("inch", "in"),
    ("feet", "ft"),
    ("foot", "ft"),
    ("usft", "usft"),
    ("ftus", "usft"),
    ("us ft", "usft"),
    ("mm", "mm"),
    ("cm", "cm"),
    ("in", "in"),
    ("ft", "ft"),
    ("m", "m"),
    ("nmi", ""),
];

fn word(s: &str) -> Option<&'static str> {
    let w = s.trim().to_lowercase();
    let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
    WORDS
        .iter()
        .find(|(a, _)| w == *a || w.starts_with(&format!("{a} ")) || w.starts_with(&format!("{a},")) || w.starts_with(&format!("{a};")))
        .map(|(_, u)| *u)
        .filter(|u| !u.is_empty())
}

/// `statedInText(text)`: a length unit stated in the first eight lines — `units: ft`, `# unit = meters`, or headings that
/// carry one unit in brackets (`Easting (m)`). Two different units in the headings state nothing (the file is asked about).
pub fn stated_in_text(text: &str) -> Option<String> {
    let head: String = text.chars().take(4000).collect();
    let mut lines = head.lines().take(8).collect::<Vec<_>>().join("\n").to_lowercase();
    if lines.is_empty() {
        return None;
    }
    // "units: ft" / "unit = meters"
    let bytes = lines.as_bytes();
    let mut i = 0usize;
    while let Some(off) = lines.get(i..).and_then(|r| r.find("unit")) {
        let at = i + off;
        let after = lines.get(at + 4..).unwrap_or("");
        let after = after.trim_start_matches('s').trim_start();
        if let Some(rest) = after.strip_prefix(':').or_else(|| after.strip_prefix('=')) {
            let wordpart: String = rest.trim_start().chars().take_while(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
            if let Some(u) = word(&wordpart) {
                return Some(u.to_string());
            }
        }
        i = at + 4;
        if i >= bytes.len() {
            break;
        }
    }
    // headings in brackets: one unit only
    let mut found: Vec<&'static str> = Vec::new();
    let mut rest = lines.as_str();
    while let Some(open) = rest.find(['(', '[']) {
        let tail = rest.get(open + 1..).unwrap_or("");
        if let Some(close) = tail.find([')', ']']) {
            if let Some(u) = word(tail.get(..close).unwrap_or(""))
                && !found.contains(&u)
            {
                found.push(u);
            }
            rest = tail.get(close + 1..).unwrap_or("");
        } else {
            break;
        }
    }
    lines.clear();
    (found.len() == 1).then(|| found.first().copied().unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_key_is_name_size_and_time_in_lower_case() {
        // pinned by running import-units.js under node
        assert_eq!(file_key("Plan.DWG", Some(12.6), Some(99.0)), "plan.dwg|13|99");
        assert_eq!(file_key("Plan.dwg", None, None), "plan.dwg||");
        assert_eq!(file_key("", Some(1.0), Some(2.0)), "");
    }

    #[test]
    fn the_rule_is_stated_then_remembered_then_ask() {
        let mut st = Store::default();
        let key = file_key("a.dwg", Some(10.0), Some(5.0));
        assert_eq!(decide(&key, Some("ft"), &st, false), (How::Stated, Some("ft")));
        assert_eq!(decide(&key, None, &st, false), (How::Ask, None));
        assert!(st.remember(&key, "m", 1000.0));
        assert_eq!(decide(&key, None, &st, false), (How::Remembered, Some("m")));
        // a bad stated unit is not a statement (an upper-case name is not a unit id)
        assert_eq!(decide(&key, Some("Furlong"), &st, false), (How::Remembered, Some("m")));
        // "again" asks although the file was answered
        assert_eq!(decide(&key, None, &st, true), (How::Ask, None));
    }

    #[test]
    fn a_name_only_key_matches_the_newest_answer_of_that_name() {
        let mut st = Store::default();
        st.remember("plan.dwg|10|5", "ft", 100.0);
        st.remember("plan.dwg|20|6", "m", 200.0);
        assert_eq!(st.recall("plan.dwg||"), Some("m"));
        // the reference's full-key recall falls back only to an answer given for the name alone
        assert_eq!(st.recall("plan.dwg|99|99"), None);
        st.remember("plan.dwg||", "in", 50.0);
        assert_eq!(st.recall("plan.dwg|99|99"), Some("in"));
        // a full file's own answer wins over the name's
        assert_eq!(st.recall("plan.dwg|10|5"), Some("ft"));
    }

    #[test]
    fn forget_one_file_or_everything() {
        let mut st = Store::default();
        st.remember("a.dwg|1|1", "mm", 1.0);
        st.remember("b.dwg|2|2", "cm", 2.0);
        st.forget(Some("a.dwg||"));
        assert_eq!(st.recall("a.dwg|1|1"), None);
        st.forget(None);
        assert!(st.map.is_empty());
    }

    #[test]
    fn the_store_keeps_the_most_recent_three_hundred() {
        let mut st = Store::default();
        for i in 0..320 {
            assert!(st.remember(&format!("f{i}.dwg||"), "mm", f64::from(i)));
        }
        assert_eq!(st.map.len(), MAX_FILES);
        assert_eq!(st.recall("f0.dwg||"), None);
        assert_eq!(st.recall("f319.dwg||"), Some("mm"));
    }

    #[test]
    fn a_text_file_states_its_unit_in_words_or_headings() {
        // pinned by running import-units.js under node
        assert_eq!(stated_in_text("units: ft\n1 2").as_deref(), Some("ft"));
        assert_eq!(stated_in_text("# unit = meters\n").as_deref(), Some("m"));
        assert_eq!(stated_in_text("Easting (m), Northing (m)\n1,2").as_deref(), Some("m"));
        assert_eq!(stated_in_text("x (m), y (ft)\n1,2"), None, "two units state nothing");
        assert_eq!(stated_in_text("1 2 3"), None);
    }

    #[test]
    fn a_unit_id_is_checked_and_the_table_is_the_reference_s() {
        for (u, mm) in MM_PER {
            assert!(is_unit(u));
            assert!(mm > 0.0);
        }
        assert!(is_unit("usft"));
        assert!(!is_unit("Furlong"));
        assert!(!is_unit(""));
        assert!((MM_PER[5].1 - 304.800_609_601_219_2).abs() < 1e-9);
    }
}
