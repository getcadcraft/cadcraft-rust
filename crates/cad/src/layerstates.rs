//! layerstates.js (CadCraft 0.12.1, ORS3.8): layer states - a name, a note, and what every layer was set to when it was
//! saved. Restoring puts those back, for the properties the caller chooses, as **one** undo step.
//!
//! The record lives where 0.12.1 keeps it: `doc.meta.layerStates`, written by `classes-file.js` into the classes block of
//! DXF and DWG, so the states travel with the drawing. The shape is the reference's, field for field:
//!
//! ```text
//! { name, description, saved (ISO date, UTC), current (layer name),
//!   layers: [{ name, on, frozen, locked, plot, color, linetype, lineweight,
//!              newVpFrozen?, pstyle?, transparency?, description? }] }
//! ```
//!
//! Two rules are the reference's and are easy to lose: the **current layer is never turned off or frozen** by a restore
//! (it is kept on and thawed, and named in `kept`), and a layer the drawing no longer has is **left out** (listed in
//! `missing`), not made again.

use std::string::{String, ToString};
use std::vec::Vec;

use serde_json::Value;

use crate::Obj;
use crate::doc::{Doc, Layer, LayerState as Table};
use crate::entity::Color;

/// The properties a restore can take, in the order a dialog lists them (0.12.1 `RESTORE_KEYS`).
pub const RESTORE_KEYS: [&str; 12] =
    ["on", "frozen", "locked", "plot", "color", "linetype", "lineweight", "vpfreeze", "pstyle", "transparency", "description", "current"];

/// What a restore takes when nothing is chosen: every property but the current layer.
pub const DEFAULT_KEYS: [&str; 11] =
    ["on", "frozen", "locked", "plot", "color", "linetype", "lineweight", "vpfreeze", "pstyle", "transparency", "description"];

/// 0.12.1's caps: `MAX` states per drawing, `MAX_LAYERS` layers per state.
pub const MAX_STATES: usize = 200;
pub const MAX_LAYERS: usize = 50_000;

fn name_of(s: &str) -> String {
    // 0.12.1: control characters removed, trimmed, 255 bytes at most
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
    out.trim().to_string()
}

fn text_of(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        out.push(if ch.is_control() { ' ' } else { ch });
        if out.len() >= 1000 {
            break;
        }
    }
    out.trim().to_string()
}

/// What one layer was set to (0.12.1 `cleanLayer`).
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub name: String,
    pub on: bool,
    pub frozen: bool,
    pub locked: bool,
    pub plot: bool,
    pub color: Color,
    pub linetype: String,
    pub lineweight: f64,
    pub new_vp_frozen: Option<bool>,
    pub pstyle: Option<String>,
    pub transparency: Option<f64>,
    pub description: Option<String>,
}

impl Snapshot {
    /// The layer as it is now.
    pub fn of(layer: &Layer) -> Snapshot {
        let extra = |k: &str| layer.extra.get(k).cloned();
        Snapshot {
            name: layer.name.clone(),
            on: layer.on,
            frozen: layer.frozen,
            locked: layer.locked,
            plot: layer.plot,
            color: layer.color.clone(),
            linetype: layer.linetype.clone().unwrap_or_else(|| "Continuous".to_string()),
            lineweight: layer.lineweight.unwrap_or(-3.0),
            new_vp_frozen: layer.new_vp_frozen.filter(|v| *v),
            pstyle: extra("pstyle").and_then(|v| v.as_str().map(str::to_string)).filter(|s| !s.is_empty()),
            transparency: extra("transparency").and_then(|v| v.as_f64()).filter(|t| (0.0..=90.0).contains(t)),
            description: extra("description").and_then(|v| v.as_str().map(str::to_string)).filter(|s| !s.is_empty()),
        }
    }

    /// Untrusted data (a file) made safe; `None` for an entry with no name (0.12.1 `cleanLayer`).
    pub fn from_value(v: &Value) -> Option<Snapshot> {
        let name = name_of(v.get("name").and_then(Value::as_str).unwrap_or(""));
        if name.is_empty() {
            return None;
        }
        let boolean = |k: &str, d: bool| match v.get(k) {
            Some(Value::Bool(b)) => *b,
            _ => d,
        };
        let color = match v.get("color") {
            Some(Value::Number(n)) => match n.as_f64() {
                Some(x) if (0.0..=256.0).contains(&x) => Color::Num(x),
                _ => Color::Num(7.0),
            },
            Some(Value::String(s)) if is_hex(s) => Color::Str(s.to_lowercase()),
            _ => Color::Num(7.0),
        };
        let linetype = v
            .get("linetype")
            .and_then(Value::as_str)
            .map(|s| s.chars().filter(|c| !c.is_control()).take(255).collect())
            .filter(|s: &String| !s.is_empty());
        let lineweight = v.get("lineweight").and_then(Value::as_f64).filter(|w| w.abs() <= 10_000.0);
        Some(Snapshot {
            name,
            on: boolean("on", true),
            frozen: boolean("frozen", false),
            locked: boolean("locked", false),
            plot: boolean("plot", true),
            color,
            linetype: linetype.unwrap_or_else(|| "Continuous".to_string()),
            lineweight: lineweight.unwrap_or(-3.0),
            new_vp_frozen: if boolean("newVpFrozen", false) { Some(true) } else { None },
            pstyle: v
                .get("pstyle")
                .and_then(Value::as_str)
                .map(|s| s.chars().filter(|c| !c.is_control()).take(64).collect())
                .filter(|s: &String| !s.is_empty()),
            transparency: v.get("transparency").and_then(Value::as_f64).filter(|t| (0.0..=90.0).contains(t)),
            description: v.get("description").and_then(Value::as_str).map(text_of).filter(|s| !s.is_empty()),
        })
    }

    pub fn to_value(&self) -> Value {
        let mut m = Obj::new();
        m.insert("name".into(), Value::String(self.name.clone()));
        m.insert("on".into(), Value::Bool(self.on));
        m.insert("frozen".into(), Value::Bool(self.frozen));
        m.insert("locked".into(), Value::Bool(self.locked));
        m.insert("plot".into(), Value::Bool(self.plot));
        m.insert("color".into(), self.color.to_value());
        m.insert("linetype".into(), Value::String(self.linetype.clone()));
        m.insert("lineweight".into(), serde_json::Number::from_f64(self.lineweight).map_or(Value::Null, Value::Number));
        if self.new_vp_frozen == Some(true) {
            m.insert("newVpFrozen".into(), Value::Bool(true));
        }
        if let Some(p) = &self.pstyle {
            m.insert("pstyle".into(), Value::String(p.clone()));
        }
        if let Some(t) = self.transparency {
            m.insert("transparency".into(), serde_json::Number::from_f64(t).map_or(Value::Null, Value::Number));
        }
        if let Some(d) = &self.description {
            m.insert("description".into(), Value::String(d.clone()));
        }
        Value::Object(m)
    }

    /// The value a restore compares and sets for `key` (`None` for a property the state does not record).
    fn want(&self, key: &str) -> Option<Value> {
        match key {
            "on" => Some(Value::Bool(self.on)),
            "frozen" => Some(Value::Bool(self.frozen)),
            "locked" => Some(Value::Bool(self.locked)),
            "plot" => Some(Value::Bool(self.plot)),
            "color" => Some(self.color.to_value()),
            "linetype" => Some(Value::String(self.linetype.clone())),
            "lineweight" => serde_json::Number::from_f64(self.lineweight).map(Value::Number),
            "vpfreeze" => self.new_vp_frozen.map(Value::Bool),
            "pstyle" => self.pstyle.clone().map(Value::String),
            "transparency" => self.transparency.and_then(serde_json::Number::from_f64).map(Value::Number),
            "description" => self.description.clone().map(Value::String),
            _ => None,
        }
    }
}

fn is_hex(s: &str) -> bool {
    let t = s.trim();
    t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// One named state (0.12.1's state object).
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub name: String,
    pub description: String,
    pub saved: String,
    pub current: String,
    pub layers: Vec<Snapshot>,
}

impl State {
    pub fn to_value(&self) -> Value {
        let mut m = Obj::new();
        m.insert("name".into(), Value::String(self.name.clone()));
        m.insert("description".into(), Value::String(self.description.clone()));
        m.insert("saved".into(), Value::String(self.saved.clone()));
        m.insert("current".into(), Value::String(self.current.clone()));
        m.insert("layers".into(), Value::Array(self.layers.iter().map(Snapshot::to_value).collect()));
        Value::Object(m)
    }

    pub fn from_value(v: &Value) -> Option<State> {
        let name = name_of(v.get("name").and_then(Value::as_str).unwrap_or(""));
        if name.is_empty() {
            return None;
        }
        let mut have: Vec<String> = Vec::new();
        let mut layers = Vec::new();
        if let Some(list) = v.get("layers").and_then(Value::as_array) {
            for l in list.iter().take(MAX_LAYERS) {
                if let Some(s) = Snapshot::from_value(l)
                    && !have.iter().any(|n| n.eq_ignore_ascii_case(&s.name))
                {
                    have.push(s.name.clone());
                    layers.push(s);
                }
            }
        }
        let saved = v.get("saved").and_then(Value::as_str).unwrap_or("").to_string();
        Some(State {
            name,
            description: text_of(v.get("description").and_then(Value::as_str).unwrap_or("")),
            saved,
            current: name_of(v.get("current").and_then(Value::as_str).unwrap_or("")),
            layers,
        })
    }
}

/// Every state the drawing holds, cleaned: 0.12.1 `cleanStates`, case-insensitive names, `MAX_STATES` at most.
pub fn states(doc: &Doc) -> Vec<State> {
    let Some(Value::Array(list)) = doc.meta.get("layerStates") else {
        return Vec::new();
    };
    let mut out: Vec<State> = Vec::new();
    for v in list.iter().take(MAX_STATES) {
        if let Some(s) = State::from_value(v)
            && !out.iter().any(|o| o.name.eq_ignore_ascii_case(&s.name))
        {
            out.push(s);
        }
    }
    out
}

pub fn get<'a>(list: &'a [State], name: &str) -> Option<&'a State> {
    list.iter().find(|s| s.name.eq_ignore_ascii_case(name.trim()))
}

/// Write the list back into the drawing (`doc.meta.layerStates`, null when empty). Inside a change: it is one undo step.
fn put(doc: &mut Doc, list: &[State]) -> Result<(), crate::DocError> {
    let mut patch = Obj::new();
    patch
        .insert("layerStates".into(), if list.is_empty() { Value::Null } else { Value::Array(list.iter().map(State::to_value).collect()) });
    doc.set_meta(&patch)
}

/// What `save` did.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub layers: usize,
    pub replaced: bool,
}

/// Why a save was refused (0.12.1's `error` values).
#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    /// the name was empty
    Name,
    /// the name is taken and `overwrite` was not given (the existing spelling comes back)
    Exists(String),
    /// 200 states already
    Many,
}

/// Save what every layer is set to now. A taken name (any case) is refused unless `overwrite`; replacing keeps the
/// existing spelling and, when `description` is empty, the existing note (0.12.1 `saveState`).
pub fn save(doc: &mut Doc, name: &str, description: &str, overwrite: bool, saved: &str) -> Result<Saved, SaveError> {
    let n = name_of(name);
    if n.is_empty() {
        return Err(SaveError::Name);
    }
    let list = states(doc);
    let at = list.iter().position(|s| s.name.eq_ignore_ascii_case(&n));
    if at.is_some() && !overwrite {
        let existing = at.and_then(|i| list.get(i)).map(|s| s.name.clone()).unwrap_or(n);
        return Err(SaveError::Exists(existing));
    }
    if at.is_none() && list.len() >= MAX_STATES {
        return Err(SaveError::Many);
    }
    let layers: Vec<Snapshot> = doc.layers.values().map(Snapshot::of).collect();
    let keep_note = match at.and_then(|i| list.get(i)) {
        Some(old) if description.trim().is_empty() => old.description.clone(),
        _ => text_of(description),
    };
    let state = State {
        name: match at.and_then(|i| list.get(i)) {
            Some(old) => old.name.clone(),
            None => n,
        },
        description: keep_note,
        saved: saved.to_string(),
        current: doc.current.layer.clone(),
        layers,
    };
    let mut next = list;
    match at {
        Some(i) => {
            if let Some(slot) = next.get_mut(i) {
                *slot = state.clone();
            }
        }
        None => next.push(state.clone()),
    }
    put(doc, &next).map_err(|_| SaveError::Name)?;
    Ok(Saved { name: state.name, layers: state.layers.len(), replaced: at.is_some() })
}

/// What a restore would do, computed without touching the drawing (0.12.1 `planRestore`).
#[derive(Clone, Debug)]
pub struct Plan {
    pub table: Table,
    pub missing: Vec<String>,
    pub off: Vec<String>,
    pub kept: Vec<String>,
    pub changed: usize,
    pub restored: usize,
}

/// Which keys a restore takes: the caller's, filtered to `RESTORE_KEYS`; the default set when it gives none.
pub fn keys(props: &[String]) -> Vec<String> {
    if props.is_empty() {
        return DEFAULT_KEYS.iter().map(|k| (*k).to_string()).collect();
    }
    let mut out: Vec<String> = Vec::new();
    for p in props {
        if RESTORE_KEYS.contains(&p.as_str()) && !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// The drawing's layer, as the reference's `cleanLayer` would compare it: a layer without a linetype or lineweight
/// means Continuous and -3, and the optional properties are read from the layer's extra values.
fn effective(layer: &Layer) -> Snapshot {
    Snapshot::of(layer)
}

pub fn plan(doc: &Doc, name: &str, props: &[String], off_others: bool) -> Option<Plan> {
    let list = states(doc);
    let state = get(&list, name)?;
    let keys = keys(props);
    let mut table = doc.layer_state();
    let mut changed = 0usize;
    let mut missing = Vec::new();
    let mut off = Vec::new();
    let in_state: Vec<String> = state.layers.iter().map(|l| l.name.clone()).collect();
    for sl in &state.layers {
        let Some(layer) = table.list.iter_mut().find(|l| l.name == sl.name) else {
            missing.push(sl.name.clone());
            continue;
        };
        let had = effective(layer);
        let before = layer.clone();
        for k in &keys {
            if k == "current" {
                continue;
            }
            match (sl.want(k), had.want(k)) {
                (Some(want), had) => {
                    if had.as_ref() != Some(&want) {
                        set(layer, k, &want);
                    }
                }
                (None, Some(_)) => {
                    // the state does not record it and the layer has it: drop it (0.12.1's delete)
                    if matches!(k.as_str(), "vpfreeze" | "pstyle" | "transparency" | "description") {
                        clear(layer, k);
                    }
                }
                (None, None) => {}
            }
        }
        if *layer != before {
            changed = changed.saturating_add(1);
        }
    }
    if keys.iter().any(|k| k == "current")
        && !state.current.is_empty()
        && table.list.iter().any(|l| l.name == state.current)
        && table.current != state.current
    {
        table.current = state.current.clone();
        changed = changed.saturating_add(1);
    }
    if off_others {
        let current = table.current.clone();
        for l in &mut table.list {
            if !in_state.contains(&l.name) && l.name != current && l.on {
                l.on = false;
                off.push(l.name.clone());
                changed = changed.saturating_add(1);
            }
        }
    }
    // the current layer stays on and thawed
    let mut kept = Vec::new();
    if let Some(c) = table.list.iter_mut().find(|l| l.name == table.current)
        && (!c.on || c.frozen)
    {
        c.on = true;
        c.frozen = false;
        kept.push(c.name.clone());
        changed = changed.saturating_add(1);
    }
    Some(Plan { restored: state.layers.len().saturating_sub(missing.len()), table, missing, off, kept, changed })
}

fn set(layer: &mut Layer, key: &str, v: &Value) {
    match key {
        "on" => layer.on = v.as_bool().unwrap_or(true),
        "frozen" => layer.frozen = v.as_bool().unwrap_or(false),
        "locked" => layer.locked = v.as_bool().unwrap_or(false),
        "plot" => layer.plot = v.as_bool().unwrap_or(true),
        "color" => layer.color = Color::from_value(v).unwrap_or(Color::Num(7.0)),
        "linetype" => layer.linetype = v.as_str().map(str::to_string),
        "lineweight" => layer.lineweight = v.as_f64(),
        "vpfreeze" => layer.new_vp_frozen = v.as_bool(),
        "pstyle" | "transparency" | "description" => {
            layer.extra.insert(key.to_string(), v.clone());
        }
        _ => {}
    }
}

fn clear(layer: &mut Layer, key: &str) {
    match key {
        "vpfreeze" => layer.new_vp_frozen = None,
        _ => {
            layer.extra.remove(key);
        }
    }
}

/// What a restore did.
#[derive(Clone, Debug, PartialEq)]
pub struct Restored {
    pub restored: usize,
    pub missing: Vec<String>,
    pub off: Vec<String>,
    pub kept: Vec<String>,
    pub changed: usize,
}

/// Apply a state as one change: the caller wraps this in `doc.change("LAYERSTATE", …)`. Returns `None` when the name is
/// unknown (0.12.1's `error: 'missing'`).
pub fn restore(doc: &mut Doc, name: &str, props: &[String], off_others: bool) -> Result<Restored, crate::DocError> {
    let Some(p) = plan(doc, name, props, off_others) else {
        return Ok(Restored { restored: 0, missing: Vec::new(), off: Vec::new(), kept: Vec::new(), changed: 0 });
    };
    let out = Restored { restored: p.restored, missing: p.missing, off: p.off, kept: p.kept, changed: p.changed };
    if p.table != doc.layer_state() {
        doc.set_layer_state(&p.table)?;
    }
    Ok(out)
}

/// Rename a state (case-insensitive lookup; refuses a name another state has, or an empty one).
pub fn rename(doc: &mut Doc, from: &str, to: &str) -> Result<bool, crate::DocError> {
    let n = name_of(to);
    let list = states(doc);
    if n.is_empty() || list.iter().any(|s| s.name.eq_ignore_ascii_case(&n) && !s.name.eq_ignore_ascii_case(from)) {
        return Ok(false);
    }
    let Some(at) = list.iter().position(|s| s.name.eq_ignore_ascii_case(from)) else {
        return Ok(false);
    };
    let mut next = list;
    if let Some(s) = next.get_mut(at) {
        s.name = n;
    }
    put(doc, &next)?;
    Ok(true)
}

pub fn delete(doc: &mut Doc, name: &str) -> Result<bool, crate::DocError> {
    let list = states(doc);
    let next: Vec<State> = list.iter().filter(|s| !s.name.eq_ignore_ascii_case(name)).cloned().collect();
    if next.len() == list.len() {
        return Ok(false);
    }
    put(doc, &next)?;
    Ok(true)
}

pub fn describe(doc: &mut Doc, name: &str, text: &str) -> Result<bool, crate::DocError> {
    let list = states(doc);
    let Some(at) = list.iter().position(|s| s.name.eq_ignore_ascii_case(name)) else {
        return Ok(false);
    };
    let mut next = list;
    if let Some(s) = next.get_mut(at) {
        s.description = text_of(text);
    }
    put(doc, &next)?;
    Ok(true)
}

/// `stateSummary`: (layers, on and not frozen, frozen, locked).
pub fn summary(s: &State) -> (usize, usize, usize, usize) {
    let layers = s.layers.len();
    let on = s.layers.iter().filter(|l| l.on && !l.frozen).count();
    let frozen = s.layers.iter().filter(|l| l.frozen).count();
    let locked = s.layers.iter().filter(|l| l.locked).count();
    (layers, on, frozen, locked)
}

/// The notes a caller prints after a restore (0.12.1 `restoreMessage`, taken from `layerstates-ui.js`).
pub struct RestoreMessage {
    pub changed: usize,
    pub restored: usize,
    pub missing: Vec<String>,
    pub off: Vec<String>,
    pub kept: Vec<String>,
}

impl From<Restored> for RestoreMessage {
    fn from(r: Restored) -> RestoreMessage {
        RestoreMessage { changed: r.changed, restored: r.restored, missing: r.missing, off: r.off, kept: r.kept }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Doc;

    fn doc_with_layers() -> Doc {
        let mut d = Doc::default();
        let mut walls = Layer::from_value(&serde_json::json!({"name":"WALLS","color":1}));
        walls.on = false;
        walls.frozen = true;
        let dims = Layer::from_value(&serde_json::json!({"name":"DIMS","color":2,"locked":true,"lineweight":0.5}));
        let texts = Layer::from_value(&serde_json::json!({"name":"TEXT","color":3}));
        d.layers.insert(walls.name.clone(), walls);
        d.layers.insert(dims.name.clone(), dims);
        d.layers.insert(texts.name.clone(), texts);
        d.current.layer = "TEXT".to_string();
        d
    }

    fn in_change<T>(d: &mut Doc, f: impl FnOnce(&mut Doc) -> T) -> T {
        let mut out = None;
        d.change("TEST", |doc| {
            out = Some(f(doc));
            Ok(())
        })
        .expect("a change");
        out.expect("the closure ran")
    }

    #[test]
    fn a_state_records_every_layer_and_restores_it_as_one_step() {
        let mut d = doc_with_layers();
        let saved = in_change(&mut d, |d| save(d, "Plan", "first", false, "2026-12-04T00:00:00.000Z")).expect("saved");
        assert_eq!(saved.layers, 4, "the drawing's own layer 0 counts too");
        // change things: turn WALLS on, freeze TEXT (the current layer), lock DIMS off
        in_change(&mut d, |d| {
            let mut t = d.layer_state();
            if let Some(w) = t.list.iter_mut().find(|l| l.name == "WALLS") {
                w.on = true;
                w.frozen = false;
            }
            if let Some(x) = t.list.iter_mut().find(|l| l.name == "TEXT") {
                x.frozen = true;
            }
            if let Some(x) = t.list.iter_mut().find(|l| l.name == "DIMS") {
                x.locked = false;
            }
            d.set_layer_state(&t).unwrap()
        });
        let modified = d.layer_state();
        let restored = in_change(&mut d, |d| restore(d, "plan", &[], false)).expect("restore");
        assert_eq!(restored.restored, 4, "every layer came back, layer 0 included");
        let after = d.layer_state();
        let walls = after.list.iter().find(|l| l.name == "WALLS").expect("WALLS");
        assert!(!walls.on && walls.frozen, "WALLS came back off and frozen");
        let dims = after.list.iter().find(|l| l.name == "DIMS").expect("DIMS");
        assert!(dims.locked, "DIMS came back locked");
        let text = after.list.iter().find(|l| l.name == "TEXT").expect("TEXT");
        assert!(text.on && !text.frozen, "the current layer is kept on and thawed");
        assert_ne!(modified, after, "the restore changed what the edits changed");
        // one undo takes the whole restore back
        assert!(d.undo_stack.len() >= 2);
        assert_eq!(d.undo_stack.last().map(|s| s.label.clone()).as_deref(), Some("TEST"));
    }

    #[test]
    fn a_restore_can_take_one_property_and_leave_the_rest() {
        let mut d = doc_with_layers();
        in_change(&mut d, |d| save(d, "S", "", false, "")).expect("saved");
        in_change(&mut d, |d| {
            let mut t = d.layer_state();
            for l in &mut t.list {
                l.on = true;
                l.locked = false;
                // the current layer frozen: a restore that does not ask for `frozen` still keeps it thawed
                if l.name == t.current {
                    l.frozen = true;
                }
            }
            d.set_layer_state(&t).unwrap()
        });
        let r = in_change(&mut d, |d| restore(d, "S", &["locked".to_string()], false)).expect("restore");
        assert_eq!(r.restored, 4);
        assert_eq!(r.kept, vec!["TEXT".to_string()], "the current layer is kept thawed and named");
        let t = d.layer_state();
        assert!(t.list.iter().all(|l| l.on), "on was not asked for");
        assert!(t.list.iter().find(|l| l.name == "DIMS").is_some_and(|l| l.locked), "locked came back");
    }

    #[test]
    fn a_layer_the_drawing_lost_is_listed_not_made_again() {
        let mut d = doc_with_layers();
        in_change(&mut d, |d| save(d, "S", "", false, "")).expect("saved");
        let mut t = d.layer_state();
        let gone = t.list.iter().position(|l| l.name == "DIMS").expect("DIMS");
        t.list.remove(gone);
        in_change(&mut d, |d| d.set_layer_state(&t).unwrap());
        let r = in_change(&mut d, |d| restore(d, "S", &[], false)).expect("restore");
        assert_eq!(r.missing, vec!["DIMS".to_string()]);
        assert!(!d.layers.contains_key("DIMS"), "the layer was not made again");
        assert_eq!(r.restored, 3);
    }

    #[test]
    fn a_taken_name_is_refused_unless_overwritten_and_keeps_its_spelling_and_note() {
        let mut d = doc_with_layers();
        in_change(&mut d, |d| save(d, "Plan", "the note", false, "t1")).expect("saved");
        assert_eq!(in_change(&mut d, |d| save(d, "plan", "other", false, "t2")), Err(SaveError::Exists("Plan".to_string())));
        let ok = in_change(&mut d, |d| save(d, "PLAN", "", true, "t2")).expect("overwrite");
        assert_eq!(ok.name, "Plan", "the existing spelling is kept");
        assert!(ok.replaced);
        let list = states(&d);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].description, "the note", "an empty note keeps the old one");
        assert_eq!(list[0].saved, "t2");
    }

    #[test]
    fn turn_off_others_turns_off_what_the_state_does_not_name_but_not_the_current_layer() {
        let mut d = doc_with_layers();
        in_change(&mut d, |d| save(d, "S", "", false, "")).expect("saved");
        // a fourth layer the state does not know
        let mut later = Layer::from_value(&serde_json::json!({"name":"LATER","color":4}));
        later.on = true;
        let _ = in_change(&mut d, |d| -> Result<(), crate::DocError> {
            d.layers.insert(later.name.clone(), later.clone());
            Ok(())
        });
        let r = in_change(&mut d, |d| restore(d, "S", &[], true)).expect("restore");
        assert_eq!(r.off, vec!["LATER".to_string()]);
        let t = d.layer_state();
        assert!(!t.list.iter().find(|l| l.name == "LATER").expect("LATER").on);
        assert!(t.list.iter().find(|l| l.name == "TEXT").expect("TEXT").on, "the current layer stays on");
    }

    #[test]
    fn rename_delete_and_describe_keep_the_drawing_s_other_states() {
        let mut d = doc_with_layers();
        in_change(&mut d, |d| save(d, "A", "", false, "")).expect("saved A");
        in_change(&mut d, |d| save(d, "B", "", false, "")).expect("saved B");
        assert!(in_change(&mut d, |d| rename(d, "a", "A2")).expect("rename"));
        assert!(!in_change(&mut d, |d| rename(d, "A2", "b")).expect("taken"), "a name another state has is refused");
        assert!(in_change(&mut d, |d| describe(d, "A2", "note")).expect("describe"));
        assert!(in_change(&mut d, |d| delete(d, "b")).expect("delete"));
        let list = states(&d);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "A2");
        assert_eq!(list[0].description, "note");
    }

    #[test]
    fn a_file_is_cleaned_and_capped() {
        let v = serde_json::json!({
            "name": "  P\u{0}lan  ",
            "layers": [
                {"name": "A", "color": "#AABBCC", "lineweight": 99999},
                {"name": "A"},                       // a duplicate layer name is dropped
                {"color": 3},                        // no name: dropped
                {"name": "B", "transparency": 200, "pstyle": "x"}
            ]
        });
        let s = State::from_value(&v).expect("a state");
        assert_eq!(s.name, "Plan", "control characters are stripped and the name trimmed");
        assert_eq!(s.layers.len(), 2);
        assert_eq!(s.layers[0].color, Color::Str("#aabbcc".to_string()));
        assert_eq!(s.layers[0].lineweight, -3.0, "an impossible lineweight becomes ByLayer");
        assert_eq!(s.layers[1].transparency, None, "out of range");
        assert_eq!(s.layers[1].pstyle.as_deref(), Some("x"));
    }

    #[test]
    fn the_summary_counts_layers_on_frozen_and_locked() {
        let mut d = doc_with_layers();
        in_change(&mut d, |d| save(d, "S", "", false, "")).expect("saved");
        let s = &states(&d)[0];
        let (layers, on, frozen, locked) = summary(s);
        assert_eq!((layers, on, frozen, locked), (4, 3, 1, 1));
    }
}
