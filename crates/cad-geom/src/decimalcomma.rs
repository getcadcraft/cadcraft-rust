//! decimalcomma.js (CadCraft 0.12.1, 0.12 ORS2.7): a decimal comma for **typed** values, a setting that is off by
//! default.
//!
//! Where `2,5` means two and a half the comma cannot also separate x from y, so with the setting on a person's typed
//! input is read like this (the rule the reference's help also states):
//!
//! * a number prompt (distance, number, angle) or a cursor box: a comma is the decimal mark, `2,5` = `2.5`;
//! * a point prompt: x and y are separated with a **semicolon**, `2,5;3,5` = `(2.5, 3.5)`; with the cursor boxes on,
//!   `Tab` moves to the next box and the comma stays the decimal mark; polar stays `2,5<90`;
//! * a point prompt with the cursor boxes off: one comma with no semicolon and no `<` is still `x,y` (`10,20`), as
//!   always.
//!
//! Typed input only: scripts, LISP and command files never pass through here and keep the point form. The reference
//! keeps the switch in `decimalComma.on` (set by the Settings dialog); the port passes it to [`typed_text`] so the
//! rule stays pure and the engine owns the session switch.
//!
//! The three text functions are the reference's, including its quirk that a number's comma is a decimal mark wherever
//! a digit follows (`1,234.5` becomes `1.234.5`, which the number parser then refuses — the port does not improve on
//! that, because the typed text must read the same way).

#[allow(unused_imports)]
use cc_cad::js;

/// Commas that are decimal marks (a digit on one side, or a bare `,5`) → points. Nothing else is touched.
///
/// The reference is `s.replace(/(\d),(?=\d)/g, '$1.').replace(/(^|[^\d.]),(?=\d)/g, '$1.')`: the first pass turns a
/// comma between two digits into a point, the second one preceded by the start of the text or a character that is
/// neither a digit nor a point.
pub fn number_text(text: &str) -> String {
    if !text.contains(',') {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    // (\d),(?=\d) → $1.
    let mut first = String::new();
    for (i, ch) in chars.iter().enumerate() {
        let digit_before = i > 0 && chars.get(i.wrapping_sub(1)).is_some_and(|c| c.is_ascii_digit());
        let digit_after = chars.get(i.saturating_add(1)).is_some_and(|c| c.is_ascii_digit());
        if *ch == ',' && digit_before && digit_after {
            first.push('.');
        } else {
            first.push(*ch);
        }
    }
    // (^|[^\d.]),(?=\d) → $1.
    let chars: Vec<char> = first.chars().collect();
    let mut out = String::new();
    for (i, ch) in chars.iter().enumerate() {
        let before_ok = i == 0 || !chars.get(i.wrapping_sub(1)).is_some_and(|c| c.is_ascii_digit() || *c == '.');
        let digit_after = chars.get(i.saturating_add(1)).is_some_and(|c| c.is_ascii_digit());
        if *ch == ',' && before_ok && digit_after {
            out.push('.');
        } else {
            out.push(*ch);
        }
    }
    out
}

/// The length of the reference's point prefix `^\s*[@#]?\s*\*?\s*` at the start of `raw`, in characters.
fn prefix_len(chars: &[char]) -> usize {
    let mut i = 0usize;
    while chars.get(i).is_some_and(|c| js::is_ws(*c)) {
        i = i.saturating_add(1);
    }
    if chars.get(i).is_some_and(|c| *c == '@' || *c == '#') {
        i = i.saturating_add(1);
    }
    while chars.get(i).is_some_and(|c| js::is_ws(*c)) {
        i = i.saturating_add(1);
    }
    if chars.get(i) == Some(&'*') {
        i = i.saturating_add(1);
    }
    while chars.get(i).is_some_and(|c| js::is_ws(*c)) {
        i = i.saturating_add(1);
    }
    i
}

fn split_trim(body: &str, sep: char) -> Vec<String> {
    body.split(sep).map(|p| js::trim(p).to_string()).collect()
}

/// A typed point under the setting's rule, in the point form the engine reads (`x,y` / `d<a` / `d`).
///
/// Returns the text unchanged when it is not one of the shapes the rule covers (a script's form, a number, a word), so
/// the engine refuses what it always refused.
pub fn point_text(text: &str, boxes: bool) -> String {
    let raw = text;
    if !raw.contains(',') && !raw.contains(';') {
        return raw.to_string();
    }
    let chars: Vec<char> = raw.chars().collect();
    let n = prefix_len(&chars);
    let head: String = chars.get(..n).unwrap_or(&[]).iter().filter(|c| !js::is_ws(**c)).collect();
    let rest: String = chars.get(n..).unwrap_or(&[]).iter().collect();
    let body = js::trim(&rest).to_string();
    if body.contains(';') {
        // x;y — commas inside each part are decimal marks
        let parts = split_trim(&body, ';');
        if parts.len() != 2 || parts.iter().any(|p| p.is_empty() || p.contains('<')) {
            return raw.to_string();
        }
        let (Some(a), Some(b)) = (parts.first(), parts.get(1)) else { return raw.to_string() };
        return format!("{head}{},{}", number_text(a), number_text(b));
    }
    if body.contains('<') {
        // d<a — both parts may hold a decimal comma
        let parts = split_trim(&body, '<');
        if parts.len() != 2 || parts.iter().any(|p| p.is_empty() || p.contains(';')) {
            return raw.to_string();
        }
        let (Some(a), Some(b)) = (parts.first(), parts.get(1)) else { return raw.to_string() };
        return format!("{head}{}<{}", number_text(a), number_text(b));
    }
    if boxes {
        return format!("{head}{}", number_text(&body));
    }
    raw.to_string()
}

/// What to send for a prompt of that kind (`'point' | 'distance' | 'number' | 'angle'`; others as typed).
///
/// `on` is the setting; with it off every kind returns the text as typed.
pub fn typed_text(kind: &str, text: &str, boxes: bool, on: bool) -> String {
    if !on {
        return text.to_string();
    }
    match kind {
        "distance" | "number" | "angle" => number_text(text),
        "point" => point_text(text, boxes),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference's `numberText` on its own examples, and on what it deliberately leaves alone.
    #[test]
    fn a_comma_between_digits_is_a_decimal_mark() {
        assert_eq!(number_text("2,5"), "2.5");
        assert_eq!(number_text("1,5+2,25"), "1.5+2.25");
        assert_eq!(number_text("10,20"), "10.20");
        assert_eq!(number_text(",5"), ".5");
        assert_eq!(number_text(",5,"), ".5,");
        // no digit after the comma, or a point already there: untouched
        assert_eq!(number_text("x,y"), "x,y");
        assert_eq!(number_text(".,5"), ".,5");
        // the reference's own quirk, kept: every digit,digit comma is a decimal mark
        assert_eq!(number_text("1,234.5"), "1.234.5");
        assert_eq!(number_text("2.5"), "2.5");
        assert_eq!(number_text(""), "");
    }

    /// A typed point: `x;y` with decimal commas, `d<a`, `@`/`#`/`*` prefixes, and the boxes-off rule that a lone
    /// `a,b` stays x,y.
    #[test]
    fn a_semicolon_separates_a_point_and_a_lone_comma_stays_x_y() {
        assert_eq!(point_text("2,5;3,5", false), "2.5,3.5");
        assert_eq!(point_text("2,5;3,5", true), "2.5,3.5");
        assert_eq!(point_text("@2,5;3,5", false), "@2.5,3.5");
        assert_eq!(point_text("# 2,5 ; 3,5 ", false), "#2.5,3.5");
        assert_eq!(point_text("@*2,5;3,5", true), "@*2.5,3.5");
        // the boxes off: a lone comma is x,y as always
        assert_eq!(point_text("10,20", false), "10,20");
        assert_eq!(point_text("10,20,30", false), "10,20,30");
        // the boxes on: the focused box holds one value
        assert_eq!(point_text("10,20", true), "10.20");
        assert_eq!(point_text("10,20,30", true), "10.20.30");
        // polar, both ends
        assert_eq!(point_text("2,5<90", false), "2.5<90");
        assert_eq!(point_text("@1,5<33,3", false), "@1.5<33.3");
        // not one of the rule's shapes: untouched
        assert_eq!(point_text("1;2;3", false), "1;2;3");
        assert_eq!(point_text("2,5<90;3", false), "2,5<90;3");
        assert_eq!(point_text("a;b", false), "a,b");
        assert_eq!(point_text("x,y", false), "x,y");
        assert_eq!(point_text("", false), "");
    }

    /// The setting off changes nothing; on, a number prompt gets the number rule, a point prompt the point rule, and
    /// a text prompt the text as typed.
    #[test]
    fn the_rule_applies_by_prompt_kind_and_only_when_on() {
        assert_eq!(typed_text("distance", "2,5", false, false), "2,5");
        assert_eq!(typed_text("distance", "2,5", false, true), "2.5");
        assert_eq!(typed_text("number", "2,5", false, true), "2.5");
        assert_eq!(typed_text("angle", "45,5", false, true), "45.5");
        assert_eq!(typed_text("point", "2,5;3,5", false, true), "2.5,3.5");
        assert_eq!(typed_text("point", "2,5<90", false, true), "2.5<90");
        assert_eq!(typed_text("point", "10,20", true, true), "10.20");
        assert_eq!(typed_text("point", "10,20", false, true), "10,20");
        assert_eq!(typed_text("text", "a,b", true, true), "a,b");
        assert_eq!(typed_text("entity", "2,5", true, true), "2,5");
    }
}
