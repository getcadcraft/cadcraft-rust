//! xdata.js (CadCraft 0.12.1, ORS2.11): an object's extended data by application name — the store the file side
//! already carried through (`Entity::extra` key `xd`), its cleaning, its 16 KB measure, and the drawing's registered
//! application names ([`registered`], `doc.meta.regapps`). XDLIST / XDATA / REGAPP (`xdata-cmd.js`,
//! `cc-engine/src/cmd/xdata.rs`) are thin over this file.
//!
//! The store is the reference's, field for field: `e.xd = { APPNAME: [[code, value], …] }`, application names kept as
//! written and compared without case. The items are DXF's:
//!
//! ```text
//! 1000 text (255 characters at most)      1002 '{' or '}' (control braces, balanced)
//! 1003 layer name (1 to 255)              1005 handle (hex text, 1 to 16 digits, upper case)
//! 1010..1013 a point [x, y, z]            1040..1042 real
//! 1070 integer (-32768..32767)            1071 long integer (32-bit)
//! ```
//!
//! CadCraft's own records (an application name starting `CADCRAFT`) and `ACAD` are read-only. A name is registered
//! before data goes under it ([`register_app`]); the drawing keeps the names in `doc.meta.regapps`.
//!
//! Two rules of the reference are preserved on purpose and look like bugs until one reads `xdata-cmd.js`:
//! XDATA registers the application **before** the items are validated (a rejected list still leaves the registration),
//! and removing an item number past the end reports the removal while changing nothing.
//!
//! Bounds on hostile input (a file's `xd`, a project's `regapps`): items are read [`MAX_ITEMS`] per application,
//! strings are cut to [`MAX_TEXT`] characters, registration names are read [`MAX_REGAPPS`] at most, and a display of a
//! malformed value is cut to [`MAX_TEXT`]. The reference itself only validates what it writes; these caps are the
//! port's, marked where they differ.

use std::string::{String, ToString};
use std::vec::Vec;

use serde_json::{Map, Value};

use crate::doc::Doc;
use crate::entity::Entity;
use crate::js;

/// The limit other programs document for extended data on one object (16 KB); the measure follows the reference's
/// `SIZES`, which is its own (the file's layout), not checked against a saved file.
pub const XD_LIMIT: usize = 16_384;
/// The same limit as the signed number [`room`] gives back.
const XD_LIMIT_I64: i64 = 16_384;
/// A text or layer name the reference accepts: 255 characters at most.
pub const MAX_TEXT: usize = 255;
/// An application name: 1 to 31 characters.
pub const MAX_NAME: usize = 31;
/// The port's read cap on one application's item list (see the module doc).
pub const MAX_ITEMS: usize = 16_384;
/// The port's read cap on a drawing's registered application names (see the module doc).
pub const MAX_REGAPPS: usize = 4_096;

/// Where an object keeps its extended data (`e.xd`).
pub const XD_KEY: &str = "xd";
/// Where the drawing keeps its registered application names (`doc.meta.regapps`).
pub const REGAPPS_KEY: &str = "regapps";

/// Bytes an item takes in the reference's measure: an application's name counts once, when it is given.
const SIZE_APP: usize = 9;
const SIZE_BRACE: usize = 2;
const SIZE_REF: usize = 9;
const SIZE_POINT: usize = 25;
const SIZE_REAL: usize = 9;
const SIZE_SHORT: usize = 3;
const SIZE_LONG: usize = 5;
const SIZE_TEXT_HEAD: usize = 4;

/// What an item's group code means (`CODES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Brace,
    Layer,
    Handle,
    Point,
    Real,
    Integer,
    Long,
    /// a code the reference does not model (`CODES[c]` undefined → `'unknown'`)
    Other,
}

impl Kind {
    /// The kind of a group code; anything else is [`Kind::Other`].
    pub fn of(code: i64) -> Kind {
        match code {
            1000 => Kind::Text,
            1002 => Kind::Brace,
            1003 => Kind::Layer,
            1005 => Kind::Handle,
            1010..=1013 => Kind::Point,
            1040..=1042 => Kind::Real,
            1070 => Kind::Integer,
            1071 => Kind::Long,
            _ => Kind::Other,
        }
    }
    /// The word `xd.kind.<key>` names this kind (`CODES[code]` in the reference).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Text => "string",
            Kind::Brace => "brace",
            Kind::Layer => "layer",
            Kind::Handle => "handle",
            Kind::Point => "point",
            Kind::Real => "real",
            Kind::Integer => "integer",
            Kind::Long => "long",
            Kind::Other => "unknown",
        }
    }
    /// Bytes one item of this kind takes (a text's own characters are counted by [`Item::size`]).
    fn size(self) -> usize {
        match self {
            Kind::Text => SIZE_TEXT_HEAD,
            Kind::Brace => SIZE_BRACE,
            Kind::Layer | Kind::Handle => SIZE_REF,
            Kind::Point => SIZE_POINT,
            Kind::Real => SIZE_REAL,
            Kind::Integer => SIZE_SHORT,
            Kind::Long => SIZE_LONG,
            Kind::Other => 0,
        }
    }
}

/// An item's value, in the shape its code asks for.
#[derive(Clone, Debug, PartialEq)]
enum ItemValue {
    Text(String),
    Brace(bool),
    Layer(String),
    Handle(String),
    Point([f64; 3]),
    Real(f64),
    Integer(i16),
    Long(i32),
    /// what a file gave for a code the value does not fit (kept as it came, shown defensively)
    Other(Value),
}

/// One extended-data item: a DXF group code and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    code: i64,
    value: ItemValue,
}

/// The characters an application name cannot hold (`checkName`'s class: `<>/\":;?*|,=` and controls).
fn bad_name_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '<' | '>' | '/' | '\\' | '"' | ':' | ';' | '?' | '*' | '|' | ',' | '=' | '`')
}

/// `checkName(name)`: a usable application name (1 to 31 characters, trimmed, no character a table name cannot hold).
pub fn check_name(name: &str) -> bool {
    let n = name.trim();
    let len = n.encode_utf16().count();
    n == name && (1..=MAX_NAME).contains(&len) && !n.chars().any(bad_name_char)
}

/// `isOwn`: CadCraft's own records (read-only).
pub fn is_own(name: &str) -> bool {
    name.to_lowercase().starts_with("cadcraft")
}

/// `isAcad`: the other program's own records (read-only).
pub fn is_acad(name: &str) -> bool {
    name.eq_ignore_ascii_case("acad")
}

/// Characters as JavaScript's `String.length` counts them.
fn chars_js(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A string cut to [`MAX_TEXT`] JavaScript characters (the port's read cap; the reference has none).
fn clip(s: &str) -> String {
    let mut out = String::new();
    let mut n = 0usize;
    for ch in s.chars() {
        let w = ch.len_utf16();
        if n.saturating_add(w) > MAX_TEXT {
            break;
        }
        n = n.saturating_add(w);
        out.push(ch);
    }
    out
}

/// A whole number in `min..=max`, as the reference's `Number.isInteger` and range checks take one. The cast is exact:
/// the range keeps it inside `i64` and `fract() == 0` keeps the fraction out (the `allow` is for the lint, not for a
/// loose guarantee).
#[allow(clippy::cast_possible_truncation)]
fn whole(x: f64, min: f64, max: f64) -> Option<i64> {
    if !x.is_finite() || x.fract() != 0.0 || x < min || x > max {
        return None;
    }
    Some(x as i64)
}

/// `itemLine`'s number: `String(Number(Number(x).toPrecision(12)))`.
pub fn shown_number(x: f64) -> String {
    if !x.is_finite() {
        return js::num_to_string(x);
    }
    let s = std::format!("{x:.11e}");
    s.parse::<f64>().map_or_else(|_| js::num_to_string(x), js::num_to_string)
}

/// `String(v)` for a value read from nowhere we trust, cut to [`MAX_TEXT`] and a small depth.
fn js_string(v: &Value) -> String {
    fn push(out: &mut String, v: &Value, depth: u32) {
        if out.len() >= MAX_TEXT {
            return;
        }
        match v {
            Value::Null => {}
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => out.push_str(&js::num_to_string(n.as_f64().unwrap_or(f64::NAN))),
            Value::String(s) => out.push_str(&clip(s)),
            Value::Array(a) if depth < 3 => {
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    push(out, x, depth.saturating_add(1));
                }
            }
            Value::Object(_) => out.push_str("[object Object]"),
            _ => {}
        }
    }
    let mut out = String::new();
    push(&mut out, v, 0);
    clip(&out)
}

impl Item {
    fn new(code: i64, value: ItemValue) -> Item {
        Item { code, value }
    }
    /// `1000` text; `None` when it does not fit the code (more than 255 characters).
    pub fn text(s: &str) -> Option<Item> {
        (chars_js(s) <= MAX_TEXT).then(|| Item::new(1000, ItemValue::Text(s.to_string())))
    }
    /// `1003` layer name; `None` when empty or more than 255 characters.
    pub fn layer(s: &str) -> Option<Item> {
        (1..=MAX_TEXT).contains(&chars_js(s)).then(|| Item::new(1003, ItemValue::Layer(s.to_string())))
    }
    /// `1005` handle: trimmed, 1 to 16 hex digits, upper case.
    pub fn handle(s: &str) -> Option<Item> {
        let h = s.trim();
        (!h.is_empty() && h.len() <= 16 && h.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| Item::new(1005, ItemValue::Handle(h.to_uppercase())))
    }
    /// `1010` point; all three numbers finite.
    pub fn point(p: [f64; 3]) -> Option<Item> {
        p.iter().all(|x| x.is_finite()).then(|| Item::new(1010, ItemValue::Point(p)))
    }
    /// `1040` real; finite.
    pub fn real(x: f64) -> Option<Item> {
        x.is_finite().then(|| Item::new(1040, ItemValue::Real(x)))
    }
    /// `1070` integer: finite, whole, `-32768..=32767`.
    pub fn integer(x: f64) -> Option<Item> {
        whole(x, -32_768.0, 32_767.0).and_then(|n| i16::try_from(n).ok()).map(|n| Item::new(1070, ItemValue::Integer(n)))
    }
    /// `1071` long integer: finite, whole, 32-bit.
    pub fn long(x: f64) -> Option<Item> {
        whole(x, -2_147_483_648.0, 2_147_483_647.0).and_then(|n| i32::try_from(n).ok()).map(|n| Item::new(1071, ItemValue::Long(n)))
    }
    /// `1002` a control brace (`true` = Begin `{`).
    pub fn brace(begin: bool) -> Item {
        Item::new(1002, ItemValue::Brace(begin))
    }
    /// One stored `[code, value]` pair, leniently: what the list shows is what the file has, even for a value that
    /// does not fit its code (`itemLine`'s `unknown` text).
    pub fn from_value(v: &Value) -> Option<Item> {
        let a = v.as_array()?;
        let code = a.first()?.as_i64()?;
        let raw = a.get(1)?;
        let value = match Kind::of(code) {
            Kind::Text => ItemValue::Text(clip(raw.as_str().unwrap_or(""))),
            Kind::Layer => ItemValue::Layer(clip(raw.as_str().unwrap_or(""))),
            Kind::Handle => ItemValue::Handle(raw.as_str().map(|s| s.trim().to_uppercase()).unwrap_or_default()),
            Kind::Brace => match raw.as_str() {
                Some("{") => ItemValue::Brace(true),
                Some("}") => ItemValue::Brace(false),
                _ => ItemValue::Other(raw.clone()),
            },
            Kind::Point => match raw.as_array() {
                Some(p) if (2..=3).contains(&p.len()) => {
                    let x = p.first().and_then(Value::as_f64);
                    let y = p.get(1).and_then(Value::as_f64);
                    let z = p.get(2).and_then(Value::as_f64).unwrap_or(0.0);
                    match (x, y) {
                        (Some(x), Some(y)) if x.is_finite() && y.is_finite() && z.is_finite() => ItemValue::Point([x, y, z]),
                        _ => ItemValue::Other(raw.clone()),
                    }
                }
                _ => ItemValue::Other(raw.clone()),
            },
            Kind::Real => raw.as_f64().filter(|x| x.is_finite()).map_or_else(|| ItemValue::Other(raw.clone()), ItemValue::Real),
            Kind::Integer => {
                raw.as_i64().and_then(|n| i16::try_from(n).ok()).map_or_else(|| ItemValue::Other(raw.clone()), ItemValue::Integer)
            }
            Kind::Long => raw.as_i64().and_then(|n| i32::try_from(n).ok()).map_or_else(|| ItemValue::Other(raw.clone()), ItemValue::Long),
            Kind::Other => ItemValue::Other(raw.clone()),
        };
        Some(Item::new(code, value))
    }
    /// The stored `[code, value]` pair.
    pub fn to_value(&self) -> Value {
        let v = match &self.value {
            ItemValue::Text(s) | ItemValue::Layer(s) | ItemValue::Handle(s) => Value::String(s.clone()),
            ItemValue::Brace(b) => Value::String(if *b { "{" } else { "}" }.to_string()),
            ItemValue::Point(p) => Value::Array(p.iter().map(|x| Value::from(*x)).collect()),
            ItemValue::Real(x) => Value::from(*x),
            ItemValue::Integer(n) => Value::from(i64::from(*n)),
            ItemValue::Long(n) => Value::from(i64::from(*n)),
            ItemValue::Other(v) => v.clone(),
        };
        Value::Array(vec![Value::from(self.code), v])
    }
    pub fn code(&self) -> i64 {
        self.code
    }
    pub fn kind(&self) -> Kind {
        Kind::of(self.code)
    }
    /// The value as `itemLine` shows it (a point as `x, y, z`; a real to 12 significant digits).
    pub fn shown(&self) -> String {
        match &self.value {
            ItemValue::Text(s) | ItemValue::Layer(s) | ItemValue::Handle(s) => s.clone(),
            ItemValue::Brace(b) => if *b { "{" } else { "}" }.to_string(),
            ItemValue::Point(p) => {
                let parts: Vec<String> = p.iter().map(|x| shown_number(*x)).collect();
                parts.join(", ")
            }
            ItemValue::Real(x) => shown_number(*x),
            ItemValue::Integer(n) => n.to_string(),
            ItemValue::Long(n) => n.to_string(),
            ItemValue::Other(v) => js_string(v),
        }
    }
    /// This item's code with `other`'s value, when `other` is the kind of value that code holds (EDIT keeps the
    /// original code: a `1041` real stays a `1041`).
    pub fn with_same_kind(&self, other: &Item) -> Option<Item> {
        (Kind::of(self.code) == other.kind() && other.kind() != Kind::Other).then(|| Item::new(self.code, other.value.clone()))
    }
    /// Bytes this item takes in the reference's measure.
    fn size(&self) -> usize {
        match &self.value {
            ItemValue::Text(s) => SIZE_TEXT_HEAD.saturating_add(chars_js(s)),
            _ => self.kind().size(),
        }
    }
}

/// `sizeOf(items, app)`: bytes a list of items takes (an application's name counts once, when `app` is given).
pub fn size_of(items: &[Item], app: Option<&str>) -> usize {
    let base = if app.is_some() { SIZE_APP } else { 0 };
    items.iter().fold(base, |n, it| n.saturating_add(it.size()))
}

/// `room(e)`: bytes still free on the object (may be negative for data a file brought).
pub fn room(e: &Entity) -> i64 {
    let used = used(e);
    XD_LIMIT_I64.saturating_sub(i64::try_from(used).unwrap_or(i64::MAX))
}

/// `used(xd)`: every application's items in the reference's measure (an empty list counts its name).
fn used(e: &Entity) -> usize {
    let Some(Value::Object(m)) = e.extra.get(XD_KEY) else {
        return 0;
    };
    m.iter().fold(0usize, |sum, (app, v)| {
        let Value::Array(list) = v else {
            return sum;
        };
        let items: Vec<Item> = list.iter().take(MAX_ITEMS).filter_map(Item::from_value).collect();
        sum.saturating_add(size_of(&items, Some(app)))
    })
}

/// One application's data on an object, as XDLIST shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub app: String,
    pub items: Vec<Item>,
    /// CadCraft's own records, read-only
    pub own: bool,
}

/// `listOf(e)`: the applications on the object, the others by name, then CadCraft's own (read-only), also by name.
/// 0.12.1 also computes the `CADCRAFT*` records the object's fields will write (`ownOf`, `propsXdata`); those are
/// file-side here (`cc_io_cad::props`) and are not added, so an own record is listed only when the object carries it.
pub fn list_of(e: &Entity) -> Vec<App> {
    let (mut theirs, mut own): (Vec<App>, Vec<App>) = (Vec::new(), Vec::new());
    for a in apps(e) {
        if a.own {
            own.push(a);
        } else {
            theirs.push(a);
        }
    }
    sort_by_name(&mut theirs);
    sort_by_name(&mut own);
    theirs.extend(own);
    theirs
}

/// Every application with at least one item (store order, no sort; `listOf` sorts).
pub fn apps(e: &Entity) -> Vec<App> {
    let Some(Value::Object(m)) = e.extra.get(XD_KEY) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (app, v) in m {
        let Value::Array(list) = v else {
            continue;
        };
        let items: Vec<Item> = list.iter().take(MAX_ITEMS).filter_map(Item::from_value).collect();
        if items.is_empty() {
            continue;
        }
        out.push(App { app: app.clone(), items, own: is_own(app) });
    }
    out
}

/// One application's items; `None` when the object has no record under that name (an empty list is `Some([])`).
/// Names compare without case, as everywhere in the reference.
pub fn items_of(e: &Entity, app: &str) -> Option<Vec<Item>> {
    let Value::Object(m) = e.extra.get(XD_KEY)? else {
        return None;
    };
    let (_, v) = m.iter().find(|(k, _)| k.eq_ignore_ascii_case(app))?;
    let Value::Array(list) = v else {
        return Some(Vec::new());
    };
    Some(list.iter().take(MAX_ITEMS).filter_map(Item::from_value).collect())
}

fn sort_by_name(list: &mut [App]) {
    list.sort_by(|a, b| {
        let (la, lb) = (a.app.to_lowercase(), b.app.to_lowercase());
        la.cmp(&lb).then_with(|| a.app.cmp(&b.app))
    });
}

/// `registerApp`'s answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered {
    pub name: String,
    /// false when the name was there already (`ACAD`, CadCraft's own, or a registered name)
    pub added: bool,
}

/// Why [`register_app`] refused.
#[derive(Debug)]
pub enum RegError {
    /// not a usable application name
    Name,
    /// the port's [`MAX_REGAPPS`] bound on a file's registration table
    Full,
    Doc(crate::DocError),
}

impl From<crate::DocError> for RegError {
    fn from(e: crate::DocError) -> Self {
        RegError::Doc(e)
    }
}

/// `registered(doc)`: the drawing's registered application names (strings, trimmed, case-insensitively unique,
/// [`MAX_REGAPPS`] at most).
pub fn registered(doc: &Doc) -> Vec<String> {
    let Some(Value::Array(list)) = doc.meta.get(REGAPPS_KEY) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for v in list.iter().take(MAX_REGAPPS) {
        let Some(s) = v.as_str() else { continue };
        let n = s.trim();
        if n.is_empty() || out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            continue;
        }
        out.push(n.to_string());
    }
    out
}

/// `isRegistered(doc, name)`: `ACAD`, CadCraft's own, or a name in the drawing's table.
pub fn is_registered(doc: &Doc, name: &str) -> bool {
    is_acad(name) || is_own(name) || registered(doc).iter().any(|a| a.eq_ignore_ascii_case(name))
}

/// `registerApp(doc, name)`: add a name to the drawing's table (one undo step; the caller is inside `doc.change`).
pub fn register_app(doc: &mut Doc, name: &str) -> Result<Registered, RegError> {
    let n = name.trim();
    if !check_name(n) {
        return Err(RegError::Name);
    }
    if is_acad(n) || is_own(n) || is_registered(doc, n) {
        return Ok(Registered { name: n.to_string(), added: false });
    }
    let mut list = registered(doc);
    if list.len() >= MAX_REGAPPS {
        return Err(RegError::Full);
    }
    list.push(n.to_string());
    let mut patch = Map::new();
    patch.insert(REGAPPS_KEY.into(), Value::Array(list.into_iter().map(Value::String).collect()));
    doc.set_meta(&patch)?;
    Ok(Registered { name: n.to_string(), added: true })
}

/// Why [`with_app`] refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XdError {
    /// not a usable application name
    Name,
    /// `ACAD` or a `CADCRAFT*` name
    Readonly,
    /// control braces do not balance; `at` is the 1-based item (the count when the list ends open)
    Braces { at: usize },
    /// over [`XD_LIMIT`]; `over` is how many bytes
    Room { over: i64 },
}

/// `withApp(e, app, items)`: the object with that application's data replaced (`[]` removes it). The object is a copy
/// as `{ ...e }` is, and `block` is dropped as the reference drops it.
pub fn with_app(e: &Entity, app: &str, items: &[Item]) -> Result<Entity, XdError> {
    if !check_name(app) {
        return Err(XdError::Name);
    }
    if is_acad(app) || is_own(app) {
        return Err(XdError::Readonly);
    }
    if let Some(at) = brace_error(items) {
        return Err(XdError::Braces { at });
    }
    let mut xd = match e.extra.get(XD_KEY) {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let old = xd.keys().find(|k| k.eq_ignore_ascii_case(app)).cloned();
    if let Some(k) = &old {
        xd.shift_remove(k);
    }
    if !items.is_empty() {
        let key = old.unwrap_or_else(|| app.to_string());
        xd.insert(key, Value::Array(items.iter().map(Item::to_value).collect()));
    }
    let mut next = e.clone();
    if xd.is_empty() {
        next.extra.remove(XD_KEY);
    } else {
        next.extra.insert(XD_KEY.into(), Value::Object(xd));
    }
    next.extra.remove("block");
    let room = room(&next);
    if room < 0 {
        return Err(XdError::Room { over: 0i64.saturating_sub(room) });
    }
    Ok(next)
}

/// Where a list's control braces fail (`cleanItems`): the 1-based item, or the list's length when it ends open.
fn brace_error(items: &[Item]) -> Option<usize> {
    let mut depth: i32 = 0;
    for (i, it) in items.iter().enumerate() {
        if let ItemValue::Brace(b) = it.value {
            depth = if b { depth.saturating_add(1) } else { depth.saturating_sub(1) };
            if depth < 0 {
                return Some(i.saturating_add(1));
            }
        }
    }
    (depth != 0).then_some(items.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn obj(v: Value) -> Entity {
        Entity::from_value(&v)
    }

    fn item(v: Value) -> Item {
        Item::from_value(&v).expect("an item")
    }

    #[test]
    fn a_name_is_trimmed_short_and_free_of_the_class() {
        assert!(check_name("MYAPP"));
        assert!(check_name("A"));
        assert!(check_name(&"A".repeat(31)));
        assert!(!check_name(&"A".repeat(32)));
        assert!(!check_name(""));
        assert!(!check_name(" ok "), "the reference refuses an untrimmed name");
        for bad in ["bad/name", "a<b", "a>b", "a\\b", "a\"b", "a:b", "a;b", "a?b", "a*b", "a|b", "a,b", "a=b", "a`b"] {
            assert!(!check_name(bad), "{bad} is not usable");
        }
        assert!(is_own("CadCraft"), "own records are read-only and compare without case");
        assert!(is_own("CADCRAFT_DATA"));
        assert!(!is_own("CC_APPAREL"));
        assert!(is_acad("acad"));
    }

    #[test]
    fn item_values_are_checked_the_way_the_reference_checks_them() {
        assert!(Item::text("x").is_some());
        assert!(Item::text(&"x".repeat(255)).is_some());
        assert!(Item::text(&"x".repeat(256)).is_none(), "text is 255 at most");
        assert!(Item::layer("0").is_some());
        assert!(Item::layer("").is_none());
        assert!(Item::layer(&"x".repeat(256)).is_none());
        assert_eq!(Item::handle(" ff ").expect("a handle").shown(), "FF", "trimmed and upper case");
        assert!(Item::handle("xyz").is_none());
        assert!(Item::handle(&"F".repeat(17)).is_none());
        assert!(Item::point([1.0, 2.0, 0.0]).is_some());
        assert!(Item::point([f64::NAN, 2.0, 0.0]).is_none());
        assert!(Item::real(1.5).is_some());
        assert!(Item::real(f64::INFINITY).is_none());
        assert!(Item::integer(7.0).is_some());
        assert!(Item::integer(7.5).is_none());
        assert!(Item::integer(32768.0).is_none());
        assert!(Item::long(2_147_483_648.0).is_none());
        assert!(Item::integer(-32768.0).is_some());
        assert!(Item::long(2_147_483_647.0).is_some());
    }

    #[test]
    fn a_line_is_shown_as_the_reference_shows_it() {
        assert_eq!(item(json!([1040, 1.234567890123456])).shown(), "1.23456789012");
        assert_eq!(item(json!([1040, 1.5])).shown(), "1.5");
        assert_eq!(item(json!([1070, -3])).shown(), "-3");
        assert_eq!(item(json!([1010, [1.5, 2, 0]])).shown(), "1.5, 2, 0");
        assert_eq!(item(json!([1000, "hi"])).shown(), "hi");
        assert_eq!(item(json!([1002, "{"])).shown(), "{");
        assert_eq!(item(json!([1004, "ABCD"])).kind(), Kind::Other);
        assert_eq!(item(json!([1004, "ABCD"])).shown(), "ABCD");
        assert_eq!(item(json!([1010, 5])).kind(), Kind::Point, "the code names the kind even when the value is odd");
        assert_eq!(item(json!([1010, 5])).shown(), "5");
        // the measure, from the reference run: 1000+1040+1070+1010+1002 = 48 bytes, +9 with an application
        let list = [
            item(json!([1000, "hello"])),
            item(json!([1040, 2.5])),
            item(json!([1070, 1])),
            item(json!([1010, [1, 2, 3]])),
            item(json!([1002, "{"])),
        ];
        assert_eq!(size_of(&list, None), 48);
        assert_eq!(size_of(&list, Some("MYAPP")), 57);
    }

    #[test]
    fn room_is_the_limit_less_what_the_object_carries() {
        let e = obj(json!({"type": "line", "xd": {
            "ALPHA": [[1070, 3], [1040, 1.5]],
            "ZED": [[1000, "z"]]
        }}));
        // ALPHA: 9 + 3 + 9; ZED: 9 + 4 + 1 (the reference run printed 16349)
        assert_eq!(room(&e), 16_349);
        assert_eq!(room(&obj(json!({"type": "line"}))), 16_384);
        // an application with no items still counts its name (used() in the reference)
        assert_eq!(room(&obj(json!({"type": "line", "xd": {"EMPTY": []}}))), 16_375);
    }

    #[test]
    fn list_shows_others_by_name_then_cadcrafts_own() {
        let e = obj(json!({"type": "line", "xd": {
            "ZED": [[1000, "z"]],
            "alpha": [[1070, 3]],
            "CADCRAFT_MINE": [[1000, "own"]],
            "ACAD": [[1000, "theirs"]]
        }}));
        let list = list_of(&e);
        let names: Vec<(&str, bool)> = list.iter().map(|a| (a.app.as_str(), a.own)).collect();
        assert_eq!(names, [("ACAD", false), ("alpha", false), ("ZED", false), ("CADCRAFT_MINE", true)]);
        assert_eq!(items_of(&e, "ALPHA").map(|i| i.len()), Some(1), "names compare without case");
        assert_eq!(items_of(&e, "none"), None);
    }

    #[test]
    fn with_app_replaces_keeps_the_spelling_and_removes_when_empty() {
        let e = obj(json!({"type": "line", "block": "B", "xd": {"MyApp": [[1000, "old"]], "OTHER": [[1070, 1]]}}));
        let items = [Item::text("new").expect("text")];
        let next = with_app(&e, "myapp", &items).expect("replaced");
        let stored = next.extra.get(XD_KEY).and_then(Value::as_object).expect("xd");
        assert_eq!(stored.get("MyApp"), Some(&json!([[1000, "new"]])), "the spelling the drawing had stays");
        assert!(!stored.contains_key("myapp"));
        assert_eq!(next.extra.get("block"), None, "the reference drops block");
        assert_eq!(e.extra.get(XD_KEY), Some(&json!({"MyApp": [[1000, "old"]], "OTHER": [[1070, 1]]})), "the original is untouched");
        let gone = with_app(&next, "MYAPP", &[]).expect("removed");
        assert_eq!(gone.extra.get(XD_KEY), Some(&json!({"OTHER": [[1070, 1]]})));
        let none = with_app(&gone, "OTHER", &[]).expect("removed");
        assert_eq!(none.extra.get(XD_KEY), None, "the last application takes the key with it");
    }

    #[test]
    fn with_app_refuses_a_bad_name_readonly_and_unbalanced_braces() {
        let e = obj(json!({"type": "line"}));
        assert_eq!(with_app(&e, "bad/name", &[]), Err(XdError::Name));
        assert_eq!(with_app(&e, "ACAD", &[]), Err(XdError::Readonly));
        assert_eq!(with_app(&e, "CADCRAFT_X", &[]), Err(XdError::Readonly));
        let open = [Item::brace(true), Item::text("x").expect("text")];
        assert_eq!(with_app(&e, "APP", &open), Err(XdError::Braces { at: 2 }), "the list ends open at its length");
        let early = [Item::brace(false), Item::text("x").expect("text")];
        assert_eq!(with_app(&e, "APP", &early), Err(XdError::Braces { at: 1 }));
        let balanced = [Item::brace(true), Item::text("x").expect("text"), Item::brace(false)];
        assert!(with_app(&e, "APP", &balanced).is_ok());
    }

    #[test]
    fn with_app_refuses_data_over_the_limit_and_says_by_how_much() {
        let e = obj(json!({"type": "line"}));
        // each text is 4 + 255 = 259 bytes; 64 of them are 16576, over the limit by 192
        let long = Item::text(&"x".repeat(255)).expect("text");
        let items: Vec<Item> = (0..64).map(|_| long.clone()).collect();
        assert_eq!(with_app(&e, "BIG", &items), Err(XdError::Room { over: 201 }), "64 * 259 + 9 = 16585, over by 201");
    }

    #[test]
    fn registering_a_name_is_one_change_and_registering_again_does_nothing() {
        let mut d = Doc::default();
        assert!(!is_registered(&d, "MYAPP"));
        d.change("TEST", |d| {
            let r = register_app(d, " myapp ").expect("registered");
            assert!(r.added);
            Ok(())
        })
        .expect("a change");
        assert_eq!(registered(&d), ["myapp"]);
        assert!(is_registered(&d, "MYAPP"));
        let depth = d.undo_stack.len();
        d.change("TEST", |d| {
            assert!(!register_app(d, "MYAPP").expect("had").added);
            assert!(!register_app(d, "acad").expect("read only").added);
            assert!(!register_app(d, "CADCRAFT").expect("read only").added);
            Ok(())
        })
        .expect("a change");
        assert_eq!(d.undo_stack.len(), depth, "nothing to do is no undo step");
        d.change("TEST", |d| {
            assert!(matches!(register_app(d, "bad/name"), Err(RegError::Name)));
            Ok(())
        })
        .expect("a change");
        assert_eq!(registered(&d), ["myapp"]);
    }

    #[test]
    fn a_file_registration_table_is_read_bounded_and_clean() {
        let mut d = Doc::default();
        let mut list: Vec<Value> = (0..MAX_REGAPPS.saturating_add(10)).map(|i| Value::String(format!("A{i}"))).collect();
        list.push(Value::String("  TRIM  ".into()));
        list.push(Value::String("a1".into()));
        list.push(Value::from(7));
        d.meta.insert(REGAPPS_KEY.into(), Value::Array(list));
        let names = registered(&d);
        assert_eq!(names.len(), MAX_REGAPPS, "the read is capped");
        assert_eq!(names.last().map(String::as_str), Some("A4095"));
        assert!(names.iter().all(|n| !n.starts_with(' ')), "trimmed");
    }
}
