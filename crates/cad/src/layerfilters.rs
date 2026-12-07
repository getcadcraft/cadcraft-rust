//! layerfilters.js (CadCraft 0.12.1, ORS2.2): saved layer filters by rule. A filter is a name and a rule; the Layers
//! panel lists the layers a chosen filter matches. The rule is looked at again whenever the list is drawn, so a new
//! layer, or a layer whose name or switches change, joins or leaves by itself (a layer group is a fixed list instead).
//!
//! ```text
//! rule { pattern: "WALL*, *-DIM"   names, * and ? wild, comma or ; between, case does not matter, "" = any
//!        color: null | ACI number | "#rrggbb"
//!        linetype: pattern | null
//!        on, frozen, locked, plot: true | false | null (any) }
//! ```
//!
//! The records live in `doc.meta.layerFilters` (0.12.1 keeps them in its own drawing record, so they travel with the
//! file). The filter **in use** is a view of the window, not drawing data: the caller passes it to
//! [`visible_by_filter`].

use std::string::{String, ToString};
use std::vec::Vec;

use serde_json::Value;

use crate::Obj;
use crate::doc::{Doc, Layer};
use crate::entity::Color;

/// 0.12.1's cap: 200 saved filters.
pub const MAX: usize = 200;

/// The colour a rule asks for: an ACI number or `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorKey {
    /// an ACI index, 0..=256
    Num(i64),
    /// `#rrggbb`, lower case
    Hex(String),
}

fn name_of(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        if out.len() >= 64 {
            break;
        }
    }
    out.trim().to_string()
}

fn text_of(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        if out.len() >= 255 {
            break;
        }
    }
    out
}

/// One filter's rule, cleaned: `pattern ""` matches any name, `None` on a switch means "any".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    pub pattern: String,
    pub color: Option<ColorKey>,
    pub linetype: Option<String>,
    pub on: Option<bool>,
    pub frozen: Option<bool>,
    pub locked: Option<bool>,
    pub plot: Option<bool>,
}

fn tri(v: Option<&Value>) -> Option<bool> {
    match v {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

fn is_hex(s: &str) -> bool {
    let t = s.trim();
    t.len() == 7 && t.starts_with('#') && t.get(1..).is_some_and(|h| h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// 0.12.1 `cleanRule`: an object made safe, with every field present.
pub fn clean_rule(v: &Value) -> Rule {
    let o = v.as_object();
    let get = |k: &str| o.and_then(|m| m.get(k));
    let color = match get("color") {
        Some(Value::String(s)) if is_hex(s) => Some(ColorKey::Hex(s.trim().to_lowercase())),
        Some(Value::Number(n)) => n.as_i64().filter(|i| (0..=256).contains(i)).map(ColorKey::Num),
        _ => None,
    };
    Rule {
        pattern: text_of(get("pattern").and_then(Value::as_str).unwrap_or("")),
        color,
        linetype: get("linetype").and_then(Value::as_str).map(text_of).filter(|s| !s.is_empty()),
        on: tri(get("on")),
        frozen: tri(get("frozen")),
        locked: tri(get("locked")),
        plot: tri(get("plot")),
    }
}

impl Rule {
    pub fn to_value(&self) -> Value {
        let mut m = Obj::new();
        m.insert("pattern".into(), Value::String(self.pattern.clone()));
        m.insert(
            "color".into(),
            match &self.color {
                Some(ColorKey::Num(n)) => Value::Number((*n).into()),
                Some(ColorKey::Hex(h)) => Value::String(h.clone()),
                None => Value::Null,
            },
        );
        m.insert("linetype".into(), self.linetype.clone().map_or(Value::Null, Value::String));
        for (k, v) in [("on", self.on), ("frozen", self.frozen), ("locked", self.locked), ("plot", self.plot)] {
            m.insert(k.into(), v.map_or(Value::Null, Value::Bool));
        }
        Value::Object(m)
    }
}

/// One saved filter: a name and a rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub name: String,
    pub rule: Rule,
}

impl Filter {
    pub fn to_value(&self) -> Value {
        let mut m = Obj::new();
        m.insert("name".into(), Value::String(self.name.clone()));
        m.insert("rule".into(), self.rule.to_value());
        Value::Object(m)
    }
}

/// `cleanFilters`: an array made safe, names case-insensitively unique, 200 at most.
pub fn clean_filters(v: &Value) -> Vec<Filter> {
    let Some(list) = v.as_array() else { return Vec::new() };
    let mut out: Vec<Filter> = Vec::new();
    for f in list.iter().take(MAX) {
        let name = name_of(f.get("name").and_then(Value::as_str).unwrap_or(""));
        if name.is_empty() || out.iter().any(|o| o.name.eq_ignore_ascii_case(&name)) {
            continue;
        }
        out.push(Filter { name, rule: clean_rule(f.get("rule").unwrap_or(&Value::Null)) });
    }
    out
}

/// Every saved filter, cleaned (`filtersOf(doc)`).
pub fn filters(doc: &Doc) -> Vec<Filter> {
    doc.meta.get("layerFilters").map(clean_filters).unwrap_or_default()
}

pub fn get<'a>(list: &'a [Filter], name: &str) -> Option<&'a Filter> {
    list.iter().find(|f| f.name.eq_ignore_ascii_case(name.trim()))
}

/// Does a name match a pattern list ("WALL*, *-DIM": comma/semicolon between, `*` any run, `?` one character, case
/// does not matter; an empty pattern matches every name)?
pub fn name_matches(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return true;
    }
    parts.iter().any(|p| glob(p, name))
}

fn glob(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(char::to_lowercase).collect();
    let n: Vec<char> = name.chars().flat_map(char::to_lowercase).collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        match p.get(pi) {
            Some('*') => {
                star = Some((pi, ni));
                pi = pi.saturating_add(1);
            }
            Some('?') => {
                pi = pi.saturating_add(1);
                ni = ni.saturating_add(1);
            }
            Some(c) if *c == n.get(ni).copied().unwrap_or('\0') => {
                pi = pi.saturating_add(1);
                ni = ni.saturating_add(1);
            }
            _ => {
                let Some((sp, sn)) = star else { return false };
                pi = sp.saturating_add(1);
                ni = sn.saturating_add(1);
                star = Some((sp, ni));
            }
        }
    }
    while p.get(pi) == Some(&'*') {
        pi = pi.saturating_add(1);
    }
    pi == p.len()
}

/// The layer's colour as a rule sees it (0.12.1: `color ?? 7`).
fn layer_color(layer: &Layer) -> Value {
    match &layer.color {
        Color::Null => Value::from(7),
        Color::Num(n) => Value::from(*n),
        Color::Str(s) => Value::String(s.to_lowercase()),
    }
}

fn same_color(a: &Value, b: &ColorKey) -> bool {
    match (a, b) {
        (Value::Number(n), ColorKey::Num(k)) => n.as_f64().is_some_and(|f| f == *k as f64),
        (Value::String(s), ColorKey::Hex(h)) => s.eq_ignore_ascii_case(h),
        _ => false,
    }
}

/// Does one layer match a rule? `color` compares the layer's own colour; the switches compare the drawing's flags.
pub fn layer_matches(layer: &Layer, rule: &Rule) -> bool {
    if !rule.pattern.is_empty() && !name_matches(&rule.pattern, &layer.name) {
        return false;
    }
    if let Some(want) = &rule.color
        && !same_color(&layer_color(layer), want)
    {
        return false;
    }
    if let Some(pat) = &rule.linetype {
        let lt = layer.linetype.clone().unwrap_or_else(|| "Continuous".to_string());
        if !name_matches(pat, &lt) {
            return false;
        }
    }
    if let Some(want) = rule.on
        && (layer.on != want)
    {
        return false;
    }
    if let Some(want) = rule.frozen
        && layer.frozen != want
    {
        return false;
    }
    if let Some(want) = rule.locked
        && layer.locked != want
    {
        return false;
    }
    if let Some(want) = rule.plot
        && layer.plot != want
    {
        return false;
    }
    true
}

/// The layer names a filter (or a bare rule) matches, in drawing order (`matchingLayers`).
pub fn matching_layers(doc: &Doc, rule: &Rule) -> Vec<String> {
    doc.layers.values().filter(|l| layer_matches(l, rule)).map(|l| l.name.clone()).collect()
}

/// The names a filter with this name matches; an unknown name matches everything (0.12.1 `matchingLayers(doc, name)`).
pub fn matching_named(doc: &Doc, name: &str) -> Vec<String> {
    match get(&filters(doc), name) {
        Some(f) => matching_layers(doc, &f.rule),
        None => doc.layers.keys().cloned().collect(),
    }
}

fn put(doc: &mut Doc, list: &[Filter]) -> Result<(), crate::DocError> {
    let mut patch = Obj::new();
    patch.insert(
        "layerFilters".into(),
        if list.is_empty() { Value::Null } else { Value::Array(list.iter().map(Filter::to_value).collect()) },
    );
    doc.set_meta(&patch)
}

/// What `save` did (0.12.1's `{ ok, error? }`).
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub replaced: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    /// the name was empty
    Name,
    /// 200 filters already
    Many,
}

/// Add a filter, or replace the one with that name (any case); one undo step (`put` runs inside a change).
pub fn save(doc: &mut Doc, name: &str, rule: &Rule) -> Result<Saved, SaveError> {
    let n = name_of(name);
    if n.is_empty() {
        return Err(SaveError::Name);
    }
    let list = filters(doc);
    let at = list.iter().position(|f| f.name.eq_ignore_ascii_case(&n));
    if at.is_none() && list.len() >= MAX {
        return Err(SaveError::Many);
    }
    let mut next = list;
    let filter = Filter { name: at.and_then(|i| next.get(i)).map_or(n, |f| f.name.clone()), rule: rule.clone() };
    match at {
        Some(i) => {
            if let Some(slot) = next.get_mut(i) {
                *slot = filter.clone();
            }
        }
        None => next.push(filter.clone()),
    }
    put(doc, &next).map_err(|_| SaveError::Name)?;
    Ok(Saved { name: filter.name, replaced: at.is_some() })
}

pub fn delete(doc: &mut Doc, name: &str) -> Result<bool, crate::DocError> {
    let list = filters(doc);
    let next: Vec<Filter> = list.iter().filter(|f| !f.name.eq_ignore_ascii_case(name)).cloned().collect();
    if next.len() == list.len() {
        return Ok(false);
    }
    put(doc, &next)?;
    Ok(true)
}

pub fn rename(doc: &mut Doc, from: &str, to: &str) -> Result<bool, crate::DocError> {
    let n = name_of(to);
    let list = filters(doc);
    if n.is_empty() || list.iter().any(|f| f.name.eq_ignore_ascii_case(&n) && !f.name.eq_ignore_ascii_case(from)) {
        return Ok(false);
    }
    let Some(at) = list.iter().position(|f| f.name.eq_ignore_ascii_case(from)) else {
        return Ok(false);
    };
    let mut next = list;
    if let Some(f) = next.get_mut(at) {
        f.name = n;
    }
    put(doc, &next)?;
    Ok(true)
}

/// The layer names the filter in use lets through (all of them when none is in use) — 0.12.1 `visibleByFilter`.
pub fn visible_by_filter(doc: &Doc, active: Option<&str>, names: &[String]) -> Vec<String> {
    let Some(a) = active else { return names.to_vec() };
    let ok = matching_named(doc, a);
    names.iter().filter(|n| ok.iter().any(|m| m == *n)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn layer(v: Value) -> Layer {
        Layer::from_value(&v)
    }

    #[test]
    fn a_pattern_is_a_list_of_wildcards_case_does_not_matter() {
        assert!(name_matches("WALL*, *-DIM", "Walls"));
        assert!(name_matches("WALL*, *-DIM", "A-DIM"));
        assert!(!name_matches("WALL*, *-DIM", "Floor"));
        assert!(name_matches("", "anything"), "an empty pattern matches every name");
        assert!(name_matches("A?C", "abc"), "? is one character");
        assert!(!name_matches("A?C", "abbc"));
        assert!(name_matches("a;b", "B"), "; separates too");
        // the glob has to survive the backslash-free special characters a name may hold
        assert!(name_matches("A.B", "a.b"));
        assert!(!name_matches("A.B", "axb"));
    }

    #[test]
    fn a_rule_is_cleaned_the_way_the_reference_cleans_it() {
        let r = clean_rule(&json!({"pattern": " WALL*\u{0}", "color": "#AABBCC", "linetype": "", "on": true, "frozen": "yes"}));
        assert_eq!(r.pattern, " WALL*", "control characters go, the rest stays (the reference only strips them)");
        assert_eq!(r.color, Some(ColorKey::Hex("#aabbcc".to_string())));
        assert_eq!(r.linetype, None, "an empty linetype is any");
        assert_eq!(r.on, Some(true));
        assert_eq!(r.frozen, None, "only a real boolean counts");
        let r = clean_rule(&json!({"color": 300}));
        assert_eq!(r.color, None, "an ACI outside 0..=256 is dropped");
        let r = clean_rule(&json!({"color": 7}));
        assert_eq!(r.color, Some(ColorKey::Num(7)));
    }

    #[test]
    fn a_layer_matches_its_colour_linetype_and_switches() {
        let l =
            layer(json!({"name": "WALLS", "color": 1, "linetype": "DASHED", "on": false, "frozen": true, "locked": false, "plot": true}));
        assert!(layer_matches(&l, &clean_rule(&json!({"pattern": "wall*"}))));
        assert!(layer_matches(&l, &clean_rule(&json!({"color": 1}))));
        assert!(!layer_matches(&l, &clean_rule(&json!({"color": 2}))));
        assert!(layer_matches(&l, &clean_rule(&json!({"linetype": "dash*"}))));
        assert!(!layer_matches(&l, &clean_rule(&json!({"linetype": "Cont*"}))));
        assert!(layer_matches(&l, &clean_rule(&json!({"on": false, "frozen": true, "locked": false, "plot": true}))));
        assert!(!layer_matches(&l, &clean_rule(&json!({"on": true}))));
        // a layer with no linetype is Continuous, as the reference assumes
        let plain = layer(json!({"name": "0", "color": 7}));
        assert!(layer_matches(&plain, &clean_rule(&json!({"linetype": "continuous", "color": 7}))));
    }

    #[test]
    fn filters_are_unique_by_name_and_capped() {
        let v = json!([
            {"name": "Walls", "rule": {"pattern": "W*"}},
            {"name": " walls ", "rule": {"pattern": "X*"}},
            {"rule": {"pattern": "Y*"}},
            {"name": "Dims", "rule": {"pattern": "*DIM"}}
        ]);
        let list = clean_filters(&v);
        assert_eq!(list.len(), 2, "the second Walls is dropped, the nameless one too");
        assert_eq!(list[0].name, "Walls");
        assert_eq!(list[1].name, "Dims");
        assert_eq!(list[0].rule.pattern, "W*");
    }

    #[test]
    fn save_replace_delete_and_rename_are_one_undo_step_each() {
        let mut d = Doc::default();
        d.change("TEST", |d| {
            let r = clean_rule(&json!({"pattern": "W*"}));
            save(d, "Walls", &r).expect("saved");
            save(d, "Dims", &clean_rule(&json!({"pattern": "*DIM"}))).expect("saved");
            Ok(())
        })
        .unwrap();
        let list = filters(&d);
        assert_eq!(list.len(), 2);
        // replacing keeps the existing spelling
        let ok = d.change("TEST", |d| Ok(save(d, "walls", &clean_rule(&json!({"pattern": "WALL*"}))).expect("replaced"))).unwrap();
        assert!(ok.replaced);
        assert_eq!(ok.name, "Walls");
        assert_eq!(filters(&d)[0].rule.pattern, "WALL*");
        // rename refuses a taken name, accepts a free one
        let refused = d.change("TEST", |d| Ok(rename(d, "Walls", "dims"))).unwrap().unwrap();
        assert!(!refused);
        let done = d.change("TEST", |d| Ok(rename(d, "Walls", "Outer walls"))).unwrap().unwrap();
        assert!(done);
        assert_eq!(filters(&d)[0].name, "Outer walls");
        // delete
        let gone = d.change("TEST", |d| Ok(delete(d, "dims"))).unwrap().unwrap();
        assert!(gone);
        assert_eq!(filters(&d).len(), 1);
        let not_there = d.change("TEST", |d| Ok(delete(d, "nope"))).unwrap().unwrap();
        assert!(!not_there);
    }

    #[test]
    fn the_filter_in_use_narrows_the_list_and_an_unknown_one_does_not() {
        let mut d = Doc::default();
        d.change("TEST", |d| {
            save(d, "Off", &clean_rule(&json!({"on": false}))).expect("saved");
            Ok(())
        })
        .unwrap();
        let names: Vec<String> = d.layers.keys().cloned().collect();
        let all = visible_by_filter(&d, None, &names);
        assert_eq!(all.len(), names.len(), "no filter: everything");
        let none = visible_by_filter(&d, Some("Off"), &names);
        assert!(none.iter().all(|n| !d.layers.get(n).expect("a layer").on), "only the layers that are off");
        let unknown = visible_by_filter(&d, Some("No such"), &names);
        assert_eq!(unknown.len(), names.len(), "an unknown name matches everything");
    }
}
