//! Layer states in the file (0.12.1 keeps them in the classes block; ours ride a hidden block of POINT entities with
//! `CADCRAFT` xdata, the same mechanism `CADCRAFT_PARAMETRIC` and `CADCRAFT_3D` use, because that is what every writer
//! and reader in this crate already round-trips).
//!
//! The payload is the JSON of `doc.meta.layerStates`, cut into pieces the DXF string limit allows
//! (`CCLAYERSTATES<n>:<piece>`, joined in order), so it survives DXF R12, DXF 2000 and DWG alike.

use cc_cad::Doc;
use cc_io_dwg::value::Obj;
use cc_io_dwg::value::V;
use serde_json::Value;

use crate::jsv;

/// The block a drawing's layer states are kept in.
pub const BLOCK: &str = "CADCRAFT_LAYERSTATES";
/// The block a drawing's layer filters are kept in (0.12.1 keeps both in its classes block).
pub const FILTERS_BLOCK: &str = "CADCRAFT_LAYERFILTERS";
/// The block a drawing's named page setups are kept in (0.12.1 rides them in the plot style block's payload).
pub const PAGESETUPS_BLOCK: &str = "CADCRAFT_PAGESETUPS";
/// The block a drawing's plot style tables are kept in (0.12.1's own `CADCRAFT_PLOTSTYLES` block, `CCPLOT:` pieces).
pub const PLOTSTYLES_BLOCK: &str = "CADCRAFT_PLOTSTYLES";
/// The block a drawing's block parameters are kept in (0.12.1's own `CADCRAFT_BPARAMS`, `CCBPR:` pieces).
pub const BPARAMS_BLOCK: &str = "CADCRAFT_BPARAMS";

/// The `meta` records that travel this way: (block name, `meta` key, payload prefix).
pub const META_BLOCKS: [(&str, &str, &str); 5] = [
    (BLOCK, "layerStates", "CCLAYERSTATES:"),
    (FILTERS_BLOCK, "layerFilters", "CCLAYERFILTERS:"),
    (PAGESETUPS_BLOCK, "pageSetups", "CCPAGESETUPS:"),
    (PLOTSTYLES_BLOCK, "plotStyles", "CCPLOT:"),
    (BPARAMS_BLOCK, "blockParams", "CCBPR:"),
];

/// Is `name` one of the blocks above?
pub fn meta_block(name: Option<&V>) -> Option<&'static (&'static str, &'static str, &'static str)> {
    let up = jsv::upper(&jsv::str_or_empty(name));
    META_BLOCKS.iter().find(|(b, _, _)| *b == up)
}

/// `isLayerStatesBlock(name)`
pub fn is_block(name: Option<&V>) -> bool {
    jsv::upper(&jsv::str_or_empty(name)) == BLOCK
}

/// The pieces of `doc.meta.layerStates`, numbered and cut to the DXF string limit; empty when the drawing has none.
pub fn chunks(doc: &Doc) -> Vec<String> {
    chunks_of(doc, "layerStates", "CCLAYERSTATES:")
}

/// The pieces of one `meta` record (the two blocks above), numbered and cut to the DXF string limit.
pub fn chunks_of(doc: &Doc, key: &str, prefix: &str) -> Vec<String> {
    // block parameters are not a `meta` record: they are rebuilt from the definitions and references every time (0.12.1
    // `bparamsPayload(doc)`), so a block edit can never leave a stale copy behind
    if key == "blockParams" {
        return match cc_cad::blockparams::payload_text(doc) {
            Some(text) => cut(&text, prefix),
            None => Vec::new(),
        };
    }
    let Some(list) = doc.meta.get(key) else {
        return Vec::new();
    };
    // an array (layer states, filters) or an object (page setups): either may be empty
    let empty = match list {
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => true,
    };
    if empty {
        return Vec::new();
    }
    let Ok(text) = serde_json::to_string(list) else {
        return Vec::new();
    };
    if text.is_empty() {
        return Vec::new();
    }
    cut(&text, prefix)
}

/// Cut a payload into numbered pieces (0.12.1's `CC…:<n>:`): a DXF reader trims every 1000 string, so a space where a
/// piece is cut is written `\\u0020` (JSON reads it back as a space); each piece is 200 bytes of UTF-8 at most.
fn cut(text: &str, prefix: &str) -> Vec<String> {
    let text = text.replace(' ', "\\u0020");
    let mut pieces: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if cur.len().saturating_add(ch.len_utf8()) > 200 {
            pieces.push(core::mem::take(&mut cur));
        }
        cur.push(ch);
    }
    if !cur.is_empty() {
        pieces.push(cur);
    }
    pieces.into_iter().enumerate().map(|(i, p)| alloc_numbered(prefix, i, &p)).collect()
}

/// `CCLAYERSTATES:<n>:<piece>`: the prefix keeps its colon and the number follows, which is the shape `small::payload`
/// (and `CCPARAM:`) reads.
fn alloc_numbered(prefix: &str, i: usize, piece: &str) -> String {
    format!("{prefix}{i}:{piece}")
}

/// The payload text of a `CADCRAFT_LAYERSTATES` block's points, joined (doc-form entities, the DXF reader's shape).
pub fn text(ents: &[V]) -> Option<String> {
    text_of(ents, "CCLAYERSTATES:")
}

/// The payload text of any of the blocks above.
pub fn text_of(ents: &[V], prefix: &str) -> Option<String> {
    let parts = crate::small::payload(ents, prefix);
    if parts.is_empty() {
        return None;
    }
    Some(parts.join(""))
}

/// The same payload from the *raw* block entities a DWG read hands over (`xdata.CADCRAFT` = `[[1000, "…"], …]`, which
/// its importer's entity conversion does not carry into `cc`).
pub fn text_raw(ents: &[V]) -> Option<String> {
    text_raw_of(ents, "CCLAYERSTATES:")
}

/// The same payload from raw DWG block entities, for either block.
pub fn text_raw_of(ents: &[V], prefix: &str) -> Option<String> {
    let mut parts: Vec<(f64, String)> = Vec::new();
    for e in ents {
        let xd = jsv::get(Some(e), "xdata");
        let Some(list) = jsv::get(xd, "CADCRAFT") else { continue };
        for item in jsv::arr(Some(list)) {
            let pair = jsv::arr(Some(item));
            let Some(first) = pair.first() else { continue };
            if jsv::num(Some(first)) != Some(1000.0) {
                continue;
            }
            let Some(strs) = pair.get(1) else { continue };
            let text = jsv::str_nn(Some(strs));
            if let Some(rest) = text.strip_prefix(prefix)
                && let Some((n, piece)) = rest.split_once(':')
                && let Ok(n) = n.parse::<f64>()
            {
                parts.push((n, piece.to_string()));
            }
        }
    }
    parts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
    if parts.is_empty() {
        return None;
    }
    Some(parts.into_iter().map(|p| p.1).collect())
}

/// The payload as a value, when it is a non-empty array of states (a hostile file's anything else is refused).
pub fn parse(text: &str) -> Option<Value> {
    let value = serde_json::from_str::<Value>(text).ok()?;
    value.as_array().filter(|a| !a.is_empty())?;
    Some(value)
}

/// Read the payload into `meta.layerStates` (the DXF reader's own map).
pub fn apply(meta: &mut Obj, key: &'static str, text: &str) {
    if key == "blockParams" {
        if let Ok(v) = serde_json::from_str::<Value>(text) {
            apply_value(meta, key, &v);
        }
        return;
    }
    if key == "pageSetups" || key == "plotStyles" {
        if let Ok(v) = serde_json::from_str::<Value>(text) {
            apply_value(meta, key, &v);
        }
        return;
    }
    if let Some(value) = parse(text) {
        meta.set(key, jsv::from_json(&value));
    }
}

/// Store one payload a block held, checked for its record: `false` when a hostile or empty one was refused.
pub fn apply_value(meta: &mut Obj, key: &'static str, value: &Value) -> bool {
    if key == "blockParams" {
        let ok = value.as_object().is_some_and(|o| {
            o.get("format").and_then(Value::as_str) == Some("cadcraft-bparams")
                && o.get("version").and_then(Value::as_u64) == Some(1)
                && o.get("blocks").is_some_and(Value::is_array)
        });
        if !ok {
            return false;
        }
        meta.set(key, jsv::from_json(value));
        return true;
    }
    if key == "pageSetups" {
        let ps = crate::pagesetup::clean_page_setups(Some(value));
        if crate::pagesetup::is_empty(&ps) {
            return false;
        }
        meta.set(key, jsv::from_json(&crate::pagesetup::to_value(&ps)));
        return true;
    }
    if key == "plotStyles" {
        let ps = crate::plotstyle::clean_plot_styles(Some(value));
        if crate::plotstyle::is_empty(&ps) {
            return false;
        }
        meta.set(key, jsv::from_json(&crate::plotstyle::to_value(&ps)));
        return true;
    }
    if !value.as_array().is_some_and(|a| !a.is_empty()) {
        return false;
    }
    meta.set(key, jsv::from_json(value));
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_payload_is_cut_and_joined_again() {
        let long = format!("[{}]", (0..40).map(|i| format!("{{\"name\":\"STATE{i}\",\"layers\":[]}}")).collect::<Vec<_>>().join(","));
        let mut pieces: Vec<String> = Vec::new();
        let mut cur = String::new();
        for ch in long.chars() {
            if cur.len().saturating_add(ch.len_utf8()) > 200 {
                pieces.push(core::mem::take(&mut cur));
            }
            cur.push(ch);
        }
        if !cur.is_empty() {
            pieces.push(cur);
        }
        let joined: String = pieces.concat();
        assert_eq!(joined, long);
        assert!(pieces.iter().all(|p| p.len() <= 200));
    }
}
