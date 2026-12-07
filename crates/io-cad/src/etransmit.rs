//! `etransmit.js` — pack a drawing and everything it uses into one zip (0.12.1, lane pack).
//!
//! What goes in: the drawing, the drawings it links (xrefs, and theirs in turn), its pictures (IMAGEDEF), PDF / DWF / DGN
//! underlays, the font files its text styles name, the plot style table files its layouts name, and a report text. A path
//! inside a packed drawing that does not already lead to where the file sits in the zip is rewritten, only in the copy
//! that is packed: the originals are never touched. A drawing whose paths already fit is copied byte for byte.
//!
//! The port reads and patches DXF text (ASCII and binary) and DWG through `cc-io-dwg`'s reader and writer, the same
//! writer Save uses.

use std::collections::{BTreeMap, HashSet};

use cc_io_dwg::value::{Obj, V};

use crate::i18n::Catalog;
use crate::jsv;
use crate::zip::{self, DosDate};

/// The file extensions a text style names that are files.
pub const FONT_RE: [&str; 6] = ["shx", "ttf", "ttc", "otf", "pfb", "pfm"];
/// The extensions a plot style table has.
pub const STYLE_RE: [&str; 2] = ["ctb", "stb"];

/// A folder the pack reads from: `read` is `None` when there is no such file, `list` is every path it holds.
pub trait Folder {
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    fn list(&self) -> Vec<String> {
        Vec::new()
    }
}

/// The pack's folder as a fixed map of path → bytes (tests and the command line's "folder").
#[derive(Clone, Debug, Default)]
pub struct MapFolder {
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Folder for MapFolder {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }
    fn list(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }
}

/// One link a drawing names: its kind, the path as written, and the line it sits on in a DXF (an index into the lines).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub type_: String,
    pub ref_: String,
    pub at: Option<usize>,
}

/// One file in the pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackedFile {
    pub path: String,
    pub from: String,
    pub kind: String,
}

/// A file a drawing names that the pack could not find.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub from: String,
    pub ref_: String,
    pub type_: String,
    /// a bare font name is read from the computer that opens the drawing
    pub soft: bool,
}

/// What `pack_drawing` made.
#[derive(Clone, Debug, Default)]
pub struct Pack {
    pub bytes: Vec<u8>,
    pub files: Vec<PackedFile>,
    pub missing: Vec<Missing>,
    pub rewritten: Vec<String>,
    pub notes: Vec<String>,
    pub report: String,
    pub report_name: String,
}

/// The pack's inputs.
pub struct PackOpts<'a> {
    /// the drawing's file name ("Plan.dwg")
    pub name: &'a str,
    pub bytes: &'a [u8],
    /// where the drawing lives in `folder`'s own paths; default the name
    pub root_path: Option<&'a str>,
    pub folder: Option<&'a dyn Folder>,
    /// files a person picked for what was not found (lower-case file name → bytes)
    pub extra: BTreeMap<String, Vec<u8>>,
    /// plot style table names the drawing holds itself
    pub embedded: HashSet<String>,
    pub rewrite: bool,
    /// the report's date, YYYY-MM-DD (the host's clock; the pack reads no clock)
    pub date: &'a str,
    /// the zip entries' DOS stamp
    pub stamp: DosDate,
}

impl<'a> PackOpts<'a> {
    pub fn new(name: &'a str, bytes: &'a [u8], date: &'a str) -> Self {
        PackOpts {
            name,
            bytes,
            root_path: None,
            folder: None,
            extra: BTreeMap::new(),
            embedded: HashSet::new(),
            rewrite: true,
            date,
            stamp: DosDate::EPOCH,
        }
    }
}

// ---------------------------------------------------------------------------- paths

fn is_abs(p: &str) -> bool {
    let b = p.as_bytes();
    if b.first().is_some_and(|c| *c == b'/' || *c == b'\\') {
        return true;
    }
    b.len() >= 3 && b.first().is_some_and(u8::is_ascii_alphabetic) && b.get(1) == Some(&b':') && matches!(b.get(2), Some(b'/' | b'\\'))
}

fn drive_of(p: &str) -> &str {
    let b = p.as_bytes();
    if b.len() >= 2 && b.first().is_some_and(u8::is_ascii_alphabetic) && b.get(1) == Some(&b':') { p.get(..2).unwrap_or("") } else { "" }
}

/// Backslashes to slashes, `.` and `..` folded, doubled slashes gone; `None` when a relative path climbs above its start.
pub fn norm_path(p: &str) -> Option<String> {
    let s = p.replace('\\', "/");
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let drive = drive_of(s);
    let rest = if drive.is_empty() { s } else { s.get(2..).unwrap_or("") };
    let abs = rest.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for part in rest.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if !out.is_empty() {
                out.pop();
            } else if !abs {
                return None;
            }
            continue;
        }
        out.push(part);
    }
    Some(format!("{drive}{}{}", if abs { "/" } else { "" }, out.join("/")))
}

/// `dirName`: the folder part of a slash path (with "/" for a root, "" for no folder).
pub fn dir_name(p: &str) -> String {
    match p.rfind('/') {
        None => String::new(),
        Some(0) => "/".into(),
        Some(i) => p.get(..i).unwrap_or("").to_string(),
    }
}

/// `baseName`: the last part of a path, either slash.
pub fn base_name(p: &str) -> String {
    p.replace('\\', "/").rsplit('/').next().unwrap_or("").to_string()
}

fn join_path(dir: &str, r: &str) -> Option<String> {
    if is_abs(r) {
        norm_path(r)
    } else {
        let joined = if dir.is_empty() { r.replace('\\', "/") } else { format!("{dir}/{}", r.replace('\\', "/")) };
        norm_path(&joined)
    }
}

/// The path to write inside a drawing in `from_dir` for the file at `to_path`: `.\sub\a.dwg`, `..\a.dwg`.
pub fn relative_ref(from_dir: &str, to_path: &str) -> String {
    let a: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to_path.split('/').filter(|s| !s.is_empty()).collect();
    let mut k = 0usize;
    while k < a.len() && k.saturating_add(1) < b.len() && a.get(k) == b.get(k) {
        k = k.saturating_add(1);
    }
    let ups = a.len().saturating_sub(k);
    let mut parts: Vec<&str> = Vec::new();
    parts.extend(std::iter::repeat_n("..", ups));
    parts.extend(b.get(k..).unwrap_or(&[]).iter().copied());
    format!("{}{}", if ups == 0 { ".\\" } else { "" }, parts.join("\\"))
}

fn ext_is(name: &str, list: &[&str]) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    list.iter().any(|e| ext.eq_ignore_ascii_case(e))
}

fn is_drawing(name: &str) -> bool {
    ext_is(name, &["dwg", "dxf"])
}

fn is_dwg(bytes: &[u8], name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".dwg") || (bytes.get(..4) == Some(&b"AC10"[..]))
}

// ---------------------------------------------------------------------------- what a drawing names

/// A DXF text → every path-like value with the line it sits on.
pub fn scan_dxf_text(text: &str) -> Vec<Link> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<Link> = Vec::new();
    let mut sec = String::new();
    let mut ty = String::new();
    let mut blk: Option<(i64, Option<usize>, String)> = None; // flags, line, ref
    let close = |blk: &mut Option<(i64, Option<usize>, String)>, out: &mut Vec<Link>| {
        if let Some((flags, at, r)) = blk.take()
            && let Some(at) = at
            && flags & 4 != 0
        {
            out.push(Link { type_: "xref".into(), ref_: r, at: Some(at) });
        } else {
            *blk = None;
        }
    };
    let mut i = 0usize;
    while i.saturating_add(1) < lines.len() {
        let code: Option<i64> = lines.get(i).and_then(|l| l.trim().parse().ok());
        let val = lines.get(i.saturating_add(1)).copied().unwrap_or("").trim_end_matches('\r');
        let Some(code) = code else {
            i = i.saturating_add(2);
            continue;
        };
        if code == 0 {
            close(&mut blk, &mut out);
            ty = val.trim().to_ascii_uppercase();
            if ty == "BLOCK" && sec == "BLOCKS" {
                blk = Some((0, None, String::new()));
            }
            i = i.saturating_add(2);
            continue;
        }
        if code == 2 && ty == "SECTION" {
            sec = val.trim().to_ascii_uppercase();
            i = i.saturating_add(2);
            continue;
        }
        if sec == "BLOCKS" && blk.is_some() {
            let b = blk.as_mut();
            if let Some(b) = b {
                if code == 70 {
                    b.0 = val.trim().parse().unwrap_or(0);
                } else if code == 1 && !val.trim().is_empty() {
                    b.1 = Some(i.saturating_add(1));
                    b.2 = val.to_string();
                }
            }
        } else if sec == "OBJECTS" {
            if ty == "IMAGEDEF" && code == 1 && !val.trim().is_empty() {
                out.push(Link { type_: "image".into(), ref_: val.into(), at: Some(i.saturating_add(1)) });
            } else if matches!(ty.as_str(), "PDFDEFINITION" | "DWFDEFINITION" | "DGNDEFINITION") && code == 1 && !val.trim().is_empty() {
                out.push(Link { type_: "underlay".into(), ref_: val.into(), at: Some(i.saturating_add(1)) });
            } else if (ty == "LAYOUT" || ty == "PLOTSETTINGS") && code == 7 && ext_is(val.trim(), &STYLE_RE) {
                out.push(Link { type_: "plotstyle".into(), ref_: val.into(), at: Some(i.saturating_add(1)) });
            }
        } else if sec == "TABLES" && ty == "STYLE" && (code == 3 || code == 4) && ext_is(val.trim(), &FONT_RE) {
            out.push(Link { type_: "font".into(), ref_: val.into(), at: Some(i.saturating_add(1)) });
        }
        i = i.saturating_add(2);
    }
    close(&mut blk, &mut out);
    out
}

/// The same for a `cc-io-dwg` model.
pub fn scan_dwg_model(model: &Obj) -> Vec<Link> {
    let mut out = Vec::new();
    for b in jsv::arr(model.get("blocks")) {
        if !b.truthy() {
            continue;
        }
        if jsv::fin(jsv::get(Some(b), "flags")).is_some_and(|f| jsv::f2i(f) & 4 != 0)
            && let Some(p) = jsv::s(jsv::get(Some(b), "xrefPath"))
        {
            out.push(Link { type_: "xref".into(), ref_: p.to_string(), at: None });
        }
    }
    for o in jsv::arr(model.get("objects")) {
        if !o.truthy() {
            continue;
        }
        let t = jsv::str_or_empty(jsv::get(Some(o), "type"));
        if t == "IMAGEDEF" {
            if let Some(f) = jsv::s(jsv::get(Some(o), "fileName")).filter(|f| !f.is_empty()) {
                out.push(Link { type_: "image".into(), ref_: f.to_string(), at: None });
            }
        } else if matches!(t.as_str(), "PDFDEFINITION" | "DWFDEFINITION" | "DGNDEFINITION") {
            let f = jsv::s(jsv::get(Some(o), "file")).or_else(|| jsv::s(jsv::get(Some(o), "fileName")));
            if let Some(f) = f.filter(|f| !f.is_empty()) {
                out.push(Link { type_: "underlay".into(), ref_: f.to_string(), at: None });
            }
        }
    }
    if let Some(tables) = model.obj("tables") {
        for s in jsv::arr(tables.get("styles")) {
            for k in ["font", "bigFont"] {
                if let Some(f) = jsv::s(jsv::get(Some(s), k)).filter(|f| ext_is(f.trim(), &FONT_RE)) {
                    out.push(Link { type_: "font".into(), ref_: f.trim().to_string(), at: None });
                }
            }
        }
    }
    for l in jsv::arr(model.get("layouts")) {
        if let Some(paper) = jsv::get(Some(l), "paper")
            && let Some(s) = jsv::s(jsv::get(Some(paper), "styleSheet")).filter(|s| ext_is(s.trim(), &STYLE_RE))
        {
            out.push(Link { type_: "plotstyle".into(), ref_: s.trim().to_string(), at: None });
        }
    }
    out
}

fn dedupe(links: Vec<Link>) -> Vec<Link> {
    let mut seen: HashSet<(String, String)> = HashSet::new();
    links.into_iter().filter(|l| seen.insert((l.type_.clone(), l.ref_.clone()))).collect()
}

/// The drawing's format and links.
pub enum Scan {
    Dxf { text: String, binary: bool, links: Vec<Link> },
    Dwg { model: Obj, links: Vec<Link> },
}

/// `scanLinks`: a drawing's bytes and name → its format, links and (for DWG) its model.
pub fn scan_links(bytes: &[u8], name: &str) -> Result<Scan, String> {
    if is_dwg(bytes, name) {
        let model = cc_io_dwg::read_dwg(bytes, &cc_io_dwg::ReadOpts::default());
        let links = dedupe(scan_dwg_model(&model));
        return Ok(Scan::Dwg { model, links });
    }
    if crate::dxf_binary::is_binary_dxf(bytes) {
        let b = crate::dxf_binary::binary_dxf_to_text(bytes, false).map_err(|e| e.0)?;
        let links = dedupe(scan_dxf_text(&b.text));
        return Ok(Scan::Dxf { text: b.text, binary: true, links });
    }
    let text = cc_io_dwg::dxf_model::decode_dxf_bytes(bytes);
    let links = dedupe(scan_dxf_text(&text));
    Ok(Scan::Dxf { text, binary: false, links })
}

fn encode_text(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

/// New bytes with the paths in `edits` (`"type|ref"` → new ref) changed; everything else as it was.
pub fn patch_links(bytes: &[u8], name: &str, edits: &BTreeMap<String, String>) -> Result<Vec<u8>, String> {
    if edits.is_empty() {
        return Ok(bytes.to_vec());
    }
    if is_dwg(bytes, name) {
        let mut model = cc_io_dwg::read_dwg(bytes, &cc_io_dwg::ReadOpts::default());
        let fix = |t: &str, r: &str| edits.get(&format!("{t}|{r}")).cloned().unwrap_or_else(|| r.to_string());
        if let Some(V::Arr(blocks)) = model.get_mut("blocks") {
            for b in blocks {
                if let V::Obj(o) = b
                    && o.get("flags").and_then(V::as_f64).is_some_and(|f| jsv::f2i(f) & 4 != 0)
                    && let Some(V::Str(p)) = o.get("xrefPath").cloned()
                {
                    o.set("xrefPath", V::Str(fix("xref", &p)));
                }
            }
        }
        if let Some(V::Arr(objects)) = model.get_mut("objects") {
            for b in objects {
                if let V::Obj(o) = b {
                    let t = o.str("type").unwrap_or("").to_string();
                    if t == "IMAGEDEF" {
                        if let Some(V::Str(f)) = o.get("fileName").cloned() {
                            o.set("fileName", V::Str(fix("image", &f)));
                        }
                    } else if matches!(t.as_str(), "PDFDEFINITION" | "DWFDEFINITION" | "DGNDEFINITION") {
                        if let Some(V::Str(f)) = o.get("file").cloned() {
                            o.set("file", V::Str(fix("underlay", &f)));
                        } else if let Some(V::Str(f)) = o.get("fileName").cloned() {
                            o.set("fileName", V::Str(fix("underlay", &f)));
                        }
                    }
                }
            }
        }
        let version = model.str("version").unwrap_or("2000").to_string();
        let opts = cc_io_dwg::WriteOpts { version, ..Default::default() };
        return cc_io_dwg::write_dwg_opts(&model, &opts).map(|(b, _)| b);
    }
    let (text, binary) = if crate::dxf_binary::is_binary_dxf(bytes) {
        let b = crate::dxf_binary::binary_dxf_to_text(bytes, false).map_err(|e| e.0)?;
        (b.text, true)
    } else {
        (cc_io_dwg::dxf_model::decode_dxf_bytes(bytes), false)
    };
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    for l in scan_dxf_text(&text) {
        let Some(at) = l.at else { continue };
        let Some(to) = edits.get(&format!("{}|{}", l.type_, l.ref_)) else { continue };
        if let Some(slot) = lines.get_mut(at) {
            let cr = slot.ends_with('\r');
            *slot = if cr { format!("{to}\r") } else { to.clone() };
        }
    }
    let joined = lines.join("\n");
    if binary { crate::dxf_binary::text_to_binary_dxf(&joined, false).map_err(|e| e.0) } else { Ok(encode_text(&joined)) }
}

// ---------------------------------------------------------------------------- finding the files

struct Ctx<'a> {
    folder: Option<&'a dyn Folder>,
    root_dir: String,
    extra: &'a BTreeMap<String, Vec<u8>>,
    paths: Vec<String>,
}

fn try_read(folder: Option<&dyn Folder>, p: &str) -> Option<Vec<u8>> {
    let f = folder?;
    if p.is_empty() {
        return None;
    }
    f.read(p)
}

/// Where a name in a drawing points: (path, bytes) or None. The reference's order: as written from the drawing, the
/// same name beside the drawing, the same name beside the packed drawing, the same name anywhere in the folder's
/// listing (nearest first), then a picked file.
fn find_file(r: &str, from_path: &str, ctx: &Ctx<'_>) -> Option<(String, Vec<u8>)> {
    let name = base_name(r);
    let mut tried: HashSet<String> = HashSet::new();
    let mut cands: Vec<Option<String>> = vec![
        join_path(&dir_name(from_path), r),
        join_path(&dir_name(from_path), &name),
        if ctx.root_dir.is_empty() { None } else { join_path(&ctx.root_dir, &name) },
    ];
    cands.dedup();
    for p in cands.into_iter().flatten() {
        if !tried.insert(p.clone()) {
            continue;
        }
        if let Some(b) = try_read(ctx.folder, &p) {
            return Some((p, b));
        }
    }
    if !ctx.paths.is_empty() {
        let lname = name.to_lowercase();
        let mut same: Vec<&String> = ctx.paths.iter().filter(|p| base_name(p).to_lowercase() == lname).collect();
        let dir: Vec<String> =
            if from_path.contains('/') { dir_name(from_path).split('/').map(str::to_string).collect() } else { Vec::new() };
        let score = |p: &str| {
            let d = dir_name(p);
            let a: Vec<&str> = d.split('/').collect();
            let mut k = 0usize;
            while k < a.len() && k < dir.len() && a.get(k).copied() == dir.get(k).map(String::as_str) {
                k = k.saturating_add(1);
            }
            k
        };
        same.sort_by(|a, b| score(b).cmp(&score(a)).then(a.len().cmp(&b.len())));
        for p in same {
            if tried.contains(p) {
                continue;
            }
            if let Some(b) = try_read(ctx.folder, p) {
                return Some((p.clone(), b));
            }
        }
    }
    let picked = ctx.extra.get(&name.to_lowercase())?;
    Some((format!("picked/{name}"), picked.clone()))
}

fn folder_for(kind: &str) -> &'static str {
    match kind {
        "image" => "Images",
        "underlay" => "Underlays",
        "font" => "Fonts",
        "plotstyle" => "Plot Styles",
        _ => "XRefs",
    }
}

fn kind_name(cat: &Catalog, kind: &str) -> String {
    let key = match kind {
        "xref" => "etransmit.kind.xref",
        "image" => "etransmit.kind.image",
        "underlay" => "etransmit.kind.underlay",
        "font" => "etransmit.kind.font",
        "plotstyle" => "etransmit.kind.plotstyle",
        _ => return cat.t("etransmit.kind.main", &[]),
    };
    cat.t(key, &[])
}

struct Node {
    src: String,
    name: String,
    kind: String,
    bytes: Vec<u8>,
    picked: bool,
    dest: String,
    links: Vec<(Link, Option<usize>)>,
}

fn take_name(used: &mut HashSet<String>, p: &str) -> String {
    let mut q = p.to_string();
    let mut k = 2u64;
    while used.contains(&q.to_lowercase()) {
        let (stem, ext) = match p.rfind('.') {
            Some(i) if i > p.rfind('/').map_or(0, |j| j.saturating_add(1)) => (p.get(..i).unwrap_or(""), p.get(i..).unwrap_or("")),
            _ => (p, ""),
        };
        q = format!("{stem} ({k}){ext}");
        k = k.saturating_add(1);
    }
    used.insert(q.to_lowercase());
    q
}

struct ReportParts<'a> {
    root: &'a str,
    entries: &'a [(String, String)],
    missing: &'a [Missing],
    rewritten: &'a [String],
    notes: &'a [String],
    picked: &'a [String],
}

fn report_text(cat: &Catalog, date: &str, p: &ReportParts<'_>) -> String {
    let ReportParts { root, entries, missing, rewritten, notes, picked } = p;
    let mut out: Vec<String> = Vec::new();
    out.push(cat.t("etransmit.report.head", &[("file", root.to_string()), ("date", date.to_string())]));
    out.push(String::new());
    out.push(cat.t("etransmit.report.files", &[("n", entries.len().to_string())]));
    for (name, kind) in entries.iter() {
        let mut line = format!("  {name}   {}", if name == root { cat.t("etransmit.kind.main", &[]) } else { kind_name(cat, kind) });
        if rewritten.iter().any(|r| r == name) {
            line.push_str("   ");
            line.push_str(&cat.t("etransmit.report.rewritten", &[]));
        }
        out.push(line);
    }
    out.push(String::new());
    if !rewritten.is_empty() {
        out.push(cat.t("etransmit.report.rewrote", &[("n", rewritten.len().to_string())]));
        out.push(String::new());
    }
    if !picked.is_empty() {
        out.push(cat.t("etransmit.report.picked", &[("n", picked.len().to_string())]));
        out.push(String::new());
    }
    let hard: Vec<&Missing> = missing.iter().filter(|m| !m.soft).collect();
    let soft: Vec<&Missing> = missing.iter().filter(|m| m.soft).collect();
    if hard.is_empty() {
        out.push(cat.t("etransmit.report.complete", &[]));
    } else {
        out.push(cat.t("etransmit.report.missing", &[("n", hard.len().to_string())]));
        for m in hard {
            out.push(format!(
                "  {}",
                cat.t(
                    "etransmit.report.missing.row",
                    &[("ref", m.ref_.clone()), ("from", base_name(&m.from)), ("kind", kind_name(cat, &m.type_))]
                )
            ));
        }
    }
    if !soft.is_empty() {
        out.push(String::new());
        out.push(cat.t("etransmit.report.fonts", &[("n", soft.len().to_string())]));
        for m in soft {
            out.push(format!("  {}   {}", m.ref_, base_name(&m.from)));
        }
    }
    for n in notes.iter() {
        out.push(n.clone());
    }
    out.push(String::new());
    out.push(cat.t("etransmit.report.note", &[]));
    format!("{}\r\n", out.join("\r\n"))
}

fn cmp_paths(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b))
}

/// `packDrawing`: the drawing and everything it uses as one zip, with the paths rewritten.
pub fn pack_drawing(opts: &PackOpts<'_>) -> Result<Pack, String> {
    let cat = Catalog::current();
    let rp = norm_path(opts.root_path.unwrap_or(opts.name)).unwrap_or_else(|| opts.name.to_string());
    let paths: Vec<String> = opts.folder.map(|f| f.list()).unwrap_or_default().into_iter().filter_map(|p| norm_path(&p)).collect();
    let ctx = Ctx { folder: opts.folder, root_dir: dir_name(&rp), extra: &opts.extra, paths };
    let mut nodes: Vec<Node> = Vec::new();
    let mut by_src: BTreeMap<String, usize> = BTreeMap::new();
    let mut missing: Vec<Missing> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    nodes.push(Node {
        src: rp.clone(),
        name: opts.name.to_string(),
        kind: "xref".into(),
        bytes: opts.bytes.to_vec(),
        picked: false,
        dest: String::new(),
        links: Vec::new(),
    });
    by_src.insert(rp.clone(), 0);
    let mut queue: Vec<usize> = vec![0];
    let mut at = 0usize;
    while at < queue.len() {
        let i = queue.get(at).copied().unwrap_or(0);
        at = at.saturating_add(1);
        let (name, bytes) = {
            let n = nodes.get(i).ok_or("the pack lost a file")?;
            (n.name.clone(), n.bytes.clone())
        };
        let mut links_out: Vec<(Link, Option<usize>)> = Vec::new();
        if is_drawing(&name) {
            match scan_links(&bytes, &name) {
                Err(why) => notes.push(cat.t("etransmit.unread", &[("file", name.clone()), ("why", why)])),
                Ok(scan) => {
                    let links = match scan {
                        Scan::Dxf { links, .. } => links,
                        Scan::Dwg { links, .. } => links,
                    };
                    for l in links {
                        if l.type_ == "plotstyle" {
                            let b = base_name(&l.ref_).to_lowercase();
                            let stem = b.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| b.clone());
                            if opts.embedded.contains(&b) || opts.embedded.contains(&stem) {
                                continue;
                            }
                        }
                        let src = nodes.get(i).map(|n| n.src.clone()).unwrap_or_default();
                        match find_file(&l.ref_, &src, &ctx) {
                            None => {
                                missing.push(Missing {
                                    from: src,
                                    ref_: l.ref_.clone(),
                                    type_: l.type_.clone(),
                                    soft: l.type_ == "font" && !is_abs(&l.ref_),
                                });
                                links_out.push((l, None));
                            }
                            Some((path, data)) => {
                                let target = if let Some(k) = by_src.get(&path) {
                                    Some(*k)
                                } else {
                                    let k = nodes.len();
                                    nodes.push(Node {
                                        src: path.clone(),
                                        name: base_name(&path),
                                        kind: l.type_.clone(),
                                        bytes: data,
                                        picked: path.starts_with("picked/"),
                                        dest: String::new(),
                                        links: Vec::new(),
                                    });
                                    by_src.insert(path.clone(), k);
                                    if l.type_ == "xref" {
                                        queue.push(k);
                                    }
                                    Some(k)
                                };
                                links_out.push((l, target));
                            }
                        }
                    }
                }
            }
        }
        if let Some(n) = nodes.get_mut(i) {
            n.links = links_out;
        }
    }
    let mut used: HashSet<String> = HashSet::new();
    let root_dest = take_name(&mut used, opts.name);
    if let Some(n) = nodes.first_mut() {
        n.dest = root_dest.clone();
    }
    let prefix = if ctx.root_dir.is_empty() { String::new() } else { format!("{}/", ctx.root_dir) };
    for n in nodes.iter_mut().skip(1) {
        let inside = !n.picked
            && (if prefix.is_empty() { !is_abs(&n.src) } else { n.src.to_lowercase().starts_with(&prefix.to_lowercase()) })
            && n.src.len() > prefix.len();
        let p =
            if inside { n.src.get(prefix.len()..).unwrap_or(&n.src).to_string() } else { format!("{}/{}", folder_for(&n.kind), n.name) };
        n.dest = take_name(&mut used, &p);
    }
    let mut rewritten: Vec<String> = Vec::new();
    let mut entries: Vec<(String, Vec<u8>, String, String)> = Vec::new(); // name, data, kind, from
    for n in &nodes {
        let mut data = n.bytes.clone();
        if is_drawing(&n.name) && !n.links.is_empty() {
            let from_dir = dir_name(&n.dest);
            let mut edits: BTreeMap<String, String> = BTreeMap::new();
            for (l, target) in &n.links {
                let Some(t) = target.and_then(|k| nodes.get(k)) else { continue };
                if !matches!(l.type_.as_str(), "xref" | "image" | "underlay") {
                    continue;
                }
                let fits = !is_abs(&l.ref_) && join_path(&from_dir, &l.ref_).is_some_and(|p| p.to_lowercase() == t.dest.to_lowercase());
                if !fits {
                    edits.insert(format!("{}|{}", l.type_, l.ref_), relative_ref(&from_dir, &t.dest));
                }
            }
            if !edits.is_empty() && opts.rewrite {
                match patch_links(&n.bytes, &n.name, &edits) {
                    Ok(b) => {
                        data = b;
                        rewritten.push(n.dest.clone());
                    }
                    Err(why) => notes.push(cat.t("etransmit.rewrite.failed", &[("file", n.dest.clone()), ("why", why)])),
                }
            }
        }
        entries.push((n.dest.clone(), data, n.kind.clone(), n.src.clone()));
    }
    entries.sort_by(|a, b| {
        let ra = if a.0 == root_dest { 0 } else { 1 };
        let rb = if b.0 == root_dest { 0 } else { 1 };
        ra.cmp(&rb).then_with(|| cmp_paths(&a.0, &b.0))
    });
    let picked: Vec<String> = nodes.iter().filter(|n| n.picked).map(|n| n.dest.clone()).collect();
    let report_pairs: Vec<(String, String)> = entries.iter().map(|(n, _, k, _)| (n.clone(), k.clone())).collect();
    let report = report_text(
        cat,
        opts.date,
        &ReportParts { root: &root_dest, entries: &report_pairs, missing: &missing, rewritten: &rewritten, notes: &notes, picked: &picked },
    );
    let report_name =
        format!("{} {}", root_dest.rsplit_once('.').map(|(s, _)| s).unwrap_or(&root_dest), cat.t("etransmit.report.file", &[]));
    let mut zentries: Vec<(String, Vec<u8>)> = entries.iter().map(|(n, d, _, _)| (n.clone(), d.clone())).collect();
    zentries.push((report_name.clone(), report.as_bytes().to_vec()));
    let bytes = zip::zip(&zentries, opts.stamp).map_err(|e| e.0)?;
    Ok(Pack {
        bytes,
        files: entries.iter().map(|(p, _, k, f)| PackedFile { path: p.clone(), from: f.clone(), kind: k.clone() }).collect(),
        missing,
        rewritten,
        notes,
        report,
        report_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_fold_as_the_reference_does() {
        assert_eq!(norm_path("a\\b/../c").as_deref(), Some("a/c"));
        assert_eq!(norm_path("../x"), None);
        assert_eq!(norm_path("C:/x/../y").as_deref(), Some("C:/y"));
        assert_eq!(norm_path("/a/../../b").as_deref(), Some("/b"));
        assert_eq!(norm_path(".\\a").as_deref(), Some("a"));
        assert_eq!(relative_ref("", "a.dwg"), ".\\a.dwg");
        assert_eq!(relative_ref("XRefs", "XRefs/a.dwg"), ".\\a.dwg");
        assert_eq!(relative_ref("XRefs", "b.dwg"), "..\\b.dwg");
        assert_eq!(relative_ref("a/b", "a/b/c.dwg"), ".\\c.dwg");
    }

    #[test]
    fn a_dxf_text_is_scanned_for_every_kind_of_link() {
        let text = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nS\n70\n4\n1\nXRefs\\S.dxf\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nSTYLE\n0\nSTYLE\n2\nStandard\n3\narial.ttf\n4\nbig.shx\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nOBJECTS\n0\nIMAGEDEF\n1\nImages/a.png\n0\nENDSEC\n0\nEOF\n";
        let l = scan_dxf_text(text);
        let got: Vec<(String, String)> = l.into_iter().map(|x| (x.type_, x.ref_)).collect();
        assert_eq!(
            got,
            vec![
                ("xref".into(), "XRefs\\S.dxf".into()),
                ("font".into(), "arial.ttf".into()),
                ("font".into(), "big.shx".into()),
                ("image".into(), "Images/a.png".into()),
            ]
        );
    }
}
