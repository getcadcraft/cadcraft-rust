//! `dxf-binary.js`: binary DXF ⇄ the text form of the same groups. DOM-free, written from the published DXF
//! reference ("Binary DXF files") only.
//!
//! A binary DXF is the same stream of (group code, value) pairs as an ASCII DXF, stored compactly:
//!   the 22-byte signature `"AutoCAD Binary DXF\r\n\x1a\0"`, then per group
//!   - the code: 2 bytes little-endian (R13 and later), or 1 byte in the older form, where 255 means "a 2-byte code follows"
//!   - the value by the code's type: a NUL-terminated string, a 64-bit double, a 16 / 32 / 64-bit integer, one byte for a
//!     true/false group (290-299), or a binary chunk (310-319 and 1004: one length byte, then the bytes).
//!     Everything after the group stream is shared with the text reader, so this module only turns one form into the other.
//!
//! Numbers survive exactly: a double is written to text with the shortest digits that read back to the same double.
//! Strings: R2007 and later (AC1021+) are UTF-8; older files are in the header's code page, read as UTF-8 first when the
//! bytes allow it (the same rule the text reader uses for text files). Writing keeps ASCII as is and, for an older
//! version, anything else as `\U+XXXX`, so no code page table is needed to save. A NUL in a string is written as
//! `\U+0000`, the text form's own escape: the byte would end the NUL-terminated string, and replacing it would silently
//! change the value (the reference's ASCII path writes a space there, but its writers never put a raw NUL in a string;
//! the escape is lossless through the text reader's `\U+XXXX` decoding).

use crate::jsv::{self, JsErr};

/// `BINARY_DXF_SIGNATURE`
pub const BINARY_DXF_SIGNATURE: &[u8; 22] = b"AutoCAD Binary DXF\r\n\x1a\0";

/// Groups one binary or text DXF may hold (the JS has no cap; this bounds a hostile file's vectors).
const MAX_GROUPS: usize = 8_000_000;

/// The storage type of a group code's value in a binary DXF (DXF reference, "Group code value types").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupType {
    Str,
    F64,
    I16,
    I32,
    I64,
    Bool,
    Bin,
}

/// `groupType(code)`.
pub fn group_type(code: i32) -> GroupType {
    if code < 0 {
        return GroupType::Str;
    }
    let c = code.cast_unsigned();
    if c <= 9 {
        GroupType::Str
    } else if c <= 59 {
        GroupType::F64
    } else if c <= 89 {
        GroupType::I16
    } else if c <= 99 {
        GroupType::I32
    } else if c <= 109 {
        GroupType::Str
    } else if c <= 149 {
        GroupType::F64
    } else if c <= 159 {
        GroupType::Str
    } else if c <= 169 {
        GroupType::I64
    } else if c <= 179 {
        GroupType::I16
    } else if c <= 209 {
        GroupType::Str
    } else if c <= 239 {
        GroupType::F64
    } else if c <= 269 {
        GroupType::Str
    } else if c <= 289 {
        GroupType::I16
    } else if c <= 299 {
        GroupType::Bool
    } else if c <= 309 {
        GroupType::Str
    } else if c <= 319 {
        GroupType::Bin
    } else if c <= 369 {
        GroupType::Str
    } else if c <= 389 {
        GroupType::I16
    } else if c <= 399 {
        GroupType::Str
    } else if c <= 409 {
        GroupType::I16
    } else if c <= 419 {
        GroupType::Str
    } else if c <= 429 {
        GroupType::I32
    } else if c <= 439 {
        GroupType::Str
    } else if c <= 459 {
        GroupType::I32
    } else if c <= 469 {
        GroupType::F64
    } else if c <= 999 {
        GroupType::Str
    } else if c == 1004 {
        GroupType::Bin
    } else if c <= 1009 {
        GroupType::Str
    } else if c <= 1059 {
        GroupType::F64
    } else if c <= 1070 {
        GroupType::I16
    } else if c == 1071 {
        GroupType::I32
    } else {
        GroupType::Str
    }
}

/// `isBinaryDxf(bytes)`: the bytes start with the signature.
pub fn is_binary_dxf(bytes: &[u8]) -> bool {
    if bytes.len() < 22 {
        return false;
    }
    // the words; the four bytes after are checked loosely (some writers differ)
    bytes.get(..18).is_some_and(|b| b == BINARY_DXF_SIGNATURE.get(..18).unwrap_or(b))
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

fn hex_of(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len().saturating_mul(2));
    for x in b {
        s.push(char::from(HEX.get(usize::from(x >> 4)).copied().unwrap_or(b'0')));
        s.push(char::from(HEX.get(usize::from(x & 15)).copied().unwrap_or(b'0')));
    }
    s
}

/// A double as text that reads back to the same double; whole numbers keep a `.0` as DXF writers give them.
pub fn double_text(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".into()
        } else if x > 0.0 {
            "1e999".into()
        } else {
            "-1e999".into()
        };
    }
    if x == 0.0 && x.is_sign_negative() {
        return "-0.0".into();
    }
    let s = format!("{x}");
    if s.contains('.') || s.contains('e') || s.contains('E') { s } else { s + ".0" }
}

/// A value of one parsed group. Strings keep their byte range in the file.
#[derive(Clone, Debug, PartialEq)]
enum Val {
    F64(f64),
    I16(i16),
    I32(i32),
    I64(i64),
    Bool(bool),
    Bin(Vec<u8>),
    Str(usize, usize),
}

/// Why a binary DXF could not be read to its end (`at`: byte offset).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    pub at: usize,
    pub why: String,
}

struct Parsed {
    codes: Vec<i32>,
    vals: Vec<Val>,
    cut: Option<Cut>,
}

fn has(bytes: &[u8], p: usize, k: usize) -> bool {
    p.checked_add(k).is_some_and(|e| e <= bytes.len())
}

fn le_i16(bytes: &[u8], p: usize) -> i16 {
    let a = bytes.get(p).copied().unwrap_or(0);
    let b = bytes.get(p.saturating_add(1)).copied().unwrap_or(0);
    i16::from_le_bytes([a, b])
}

fn le_i32(bytes: &[u8], p: usize) -> i32 {
    let a = bytes.get(p).copied().unwrap_or(0);
    let b = bytes.get(p.saturating_add(1)).copied().unwrap_or(0);
    let c = bytes.get(p.saturating_add(2)).copied().unwrap_or(0);
    let d = bytes.get(p.saturating_add(3)).copied().unwrap_or(0);
    i32::from_le_bytes([a, b, c, d])
}

fn le_i64(bytes: &[u8], p: usize) -> i64 {
    let a = bytes.get(p).copied().unwrap_or(0);
    let b = bytes.get(p.saturating_add(1)).copied().unwrap_or(0);
    let c = bytes.get(p.saturating_add(2)).copied().unwrap_or(0);
    let d = bytes.get(p.saturating_add(3)).copied().unwrap_or(0);
    let e = bytes.get(p.saturating_add(4)).copied().unwrap_or(0);
    let f = bytes.get(p.saturating_add(5)).copied().unwrap_or(0);
    let g = bytes.get(p.saturating_add(6)).copied().unwrap_or(0);
    let h = bytes.get(p.saturating_add(7)).copied().unwrap_or(0);
    i64::from_le_bytes([a, b, c, d, e, f, g, h])
}

fn le_f64(bytes: &[u8], p: usize) -> f64 {
    let a = bytes.get(p).copied().unwrap_or(0);
    let b = bytes.get(p.saturating_add(1)).copied().unwrap_or(0);
    let c = bytes.get(p.saturating_add(2)).copied().unwrap_or(0);
    let d = bytes.get(p.saturating_add(3)).copied().unwrap_or(0);
    let e = bytes.get(p.saturating_add(4)).copied().unwrap_or(0);
    let f = bytes.get(p.saturating_add(5)).copied().unwrap_or(0);
    let g = bytes.get(p.saturating_add(6)).copied().unwrap_or(0);
    let h = bytes.get(p.saturating_add(7)).copied().unwrap_or(0);
    f64::from_le_bytes([a, b, c, d, e, f, g, h])
}

fn parse(bytes: &[u8], wide: bool, tolerant: bool) -> Result<Parsed, Cut> {
    let n = bytes.len();
    let mut codes: Vec<i32> = Vec::new();
    let mut vals: Vec<Val> = Vec::new();
    let mut p = 22usize;
    let mut fail: Option<Cut> = None;
    loop {
        if p >= n || codes.len() >= MAX_GROUPS {
            break;
        }
        let at = p;
        let code: i32;
        if wide {
            if !has(bytes, p, 2) {
                fail = Some(Cut { at, why: "cut".into() });
                break;
            }
            code = i32::from(le_i16(bytes, p));
            p = p.saturating_add(2);
        } else {
            if !has(bytes, p, 1) {
                fail = Some(Cut { at, why: "cut".into() });
                break;
            }
            let b = bytes.get(p).copied().unwrap_or(0);
            p = p.saturating_add(1);
            if b == 255 {
                if !has(bytes, p, 2) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                code = i32::from(le_i16(bytes, p));
                p = p.saturating_add(2);
            } else {
                code = i32::from(b);
            }
        }
        if !(-5..=1071).contains(&code) {
            fail = Some(Cut { at, why: format!("code {code} at byte {at}") });
            break;
        }
        let kind = group_type(code);
        let v: Val;
        match kind {
            GroupType::F64 => {
                if !has(bytes, p, 8) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                v = Val::F64(le_f64(bytes, p));
                p = p.saturating_add(8);
            }
            GroupType::I16 => {
                if !has(bytes, p, 2) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                v = Val::I16(le_i16(bytes, p));
                p = p.saturating_add(2);
            }
            GroupType::I32 => {
                if !has(bytes, p, 4) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                v = Val::I32(le_i32(bytes, p));
                p = p.saturating_add(4);
            }
            GroupType::I64 => {
                if !has(bytes, p, 8) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                v = Val::I64(le_i64(bytes, p));
                p = p.saturating_add(8);
            }
            GroupType::Bool => {
                if !has(bytes, p, 1) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                v = Val::Bool(bytes.get(p).copied().unwrap_or(0) != 0);
                p = p.saturating_add(1);
            }
            GroupType::Bin => {
                if !has(bytes, p, 1) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                let len = usize::from(bytes.get(p).copied().unwrap_or(0));
                p = p.saturating_add(1);
                if !has(bytes, p, len) {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                let chunk = bytes.get(p..p.saturating_add(len)).unwrap_or(&[]).to_vec();
                v = Val::Bin(chunk);
                p = p.saturating_add(len);
            }
            GroupType::Str => {
                let mut e = p;
                while e < n && bytes.get(e).copied() != Some(0) {
                    e = e.saturating_add(1);
                }
                if e >= n {
                    fail = Some(Cut { at, why: "cut".into() });
                    break;
                }
                v = Val::Str(p, e);
                p = e.saturating_add(1);
            }
        }
        // 0 EOF
        let is_eof = code == 0
            && kind == GroupType::Str
            && matches!(&v, Val::Str(a, b) if (*b).saturating_sub(*a) == 3
                && bytes.get(*a).copied() == Some(b'E')
                && bytes.get(a.saturating_add(1)).copied() == Some(b'O')
                && bytes.get(a.saturating_add(2)).copied() == Some(b'F'));
        codes.push(code);
        vals.push(v);
        if is_eof {
            break;
        }
    }
    let cut = fail;
    if let Some(c) = cut.clone()
        && !tolerant
    {
        return Err(c);
    }
    Ok(Parsed { codes, vals, cut })
}

/// Does this reading of the first groups look like a DXF (0 SECTION, 999 comment or 0 EOF first; codes in range)?
fn plausible(bytes: &[u8], wide: bool) -> bool {
    let end = bytes.len().min(22usize.saturating_add(4096));
    let head = bytes.get(..end).unwrap_or(&[]);
    let Ok(r) = parse(head, wide, true) else { return false };
    if r.codes.is_empty() {
        return false;
    }
    let c0 = r.codes.first().copied().unwrap_or(-1);
    if c0 != 0 && c0 != 999 {
        return false;
    }
    if c0 == 0
        && let Some(Val::Str(a, b)) = r.vals.first()
    {
        let w = bytes.get(*a..*b).unwrap_or(&[]);
        if w != b"SECTION" && w != b"EOF" {
            return false;
        }
    }
    r.codes.len() > 1 || bytes.len() < 40
}

fn ascii_of(bytes: &[u8], from: usize, to: usize) -> String {
    bytes.get(from..to).unwrap_or(&[]).iter().map(|b| char::from(*b)).collect()
}

/// The Windows-1252 code points of 0x80-0x9F (the rest is Latin-1).
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}',
    '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}', '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}',
    '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
];

fn decode_cp1252(part: &[u8]) -> String {
    let mut s = String::with_capacity(part.len());
    for b in part {
        if (0x80..=0x9f).contains(b) {
            s.push(*CP1252_HIGH.get(usize::from(b & 0x1f)).unwrap_or(&'\u{FFFD}'));
        } else {
            s.push(char::from(*b));
        }
    }
    s
}

/// `s.replace(/[\x00-\x1f]/g, c => c === '\t' ? '\t' : '^' + String.fromCharCode(c + 64))`.
fn caret(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let u = u32::from(ch);
        if u <= 0x1f && ch != '\t' {
            out.push('^');
            out.push(char::from(u8::try_from(u.saturating_add(64)).unwrap_or(b'?')));
        } else {
            out.push(ch);
        }
    }
    out
}

/// One group's value as text (`doubleText` for reals, the string as read, integers as they print).
fn text_of(bytes: &[u8], val: &Val) -> String {
    match val {
        Val::F64(x) => double_text(*x),
        Val::I16(x) => x.to_string(),
        Val::I32(x) => x.to_string(),
        Val::I64(x) => x.to_string(),
        Val::Bool(x) => i32::from(*x).to_string(),
        Val::Bin(b) => hex_of(b),
        Val::Str(a, b) => str_of(bytes, *a, *b),
    }
}

fn str_of(bytes: &[u8], from: usize, to: usize) -> String {
    let part = bytes.get(from..to).unwrap_or(&[]);
    let plain = part.iter().all(|b| (32..=126).contains(b));
    if plain {
        return ascii_of(bytes, from, to);
    }
    match core::str::from_utf8(part) {
        Ok(s) => caret(s),
        Err(_) => caret(&decode_cp1252(part)),
    }
}

/// The version and code page a binary DXF's header names (first 4000 groups).
fn header_info(bytes: &[u8], p: &Parsed) -> (String, String) {
    let mut version = String::new();
    let mut codepage = String::new();
    let n = p.codes.len().min(4000);
    let mut i = 0usize;
    while i.saturating_add(1) < n {
        if p.codes.get(i).copied() != Some(9) {
            i = i.saturating_add(1);
            continue;
        }
        let name = match p.vals.get(i) {
            Some(Val::Str(a, b)) => ascii_of(bytes, *a, *b),
            _ => String::new(),
        };
        let next = match p.vals.get(i.saturating_add(1)) {
            Some(Val::Str(a, b)) => ascii_of(bytes, *a, *b),
            _ => String::new(),
        };
        if name == "$ACADVER" {
            version = next.trim().to_uppercase();
        } else if name == "$DWGCODEPAGE" {
            codepage = next.trim().to_uppercase();
        }
        i = i.saturating_add(1);
    }
    (version, codepage)
}

/// `AC1021` and later (the UTF-8 text rule).
fn is_modern(version: &str) -> bool {
    let Some(rest) = version.strip_prefix("AC1") else { return false };
    if rest.len() != 3 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    rest.parse::<u32>().is_ok_and(|n| n >= 21)
}

/// `binaryDxfToText(bytes)` → the text form of the same groups.
#[derive(Debug)]
pub struct BinaryText {
    pub text: String,
    pub wide: bool,
    pub groups: usize,
    pub version: String,
    pub codepage: String,
    pub cut: Option<Cut>,
}

/// `binaryDxfToText(bytes)`: the text form of a binary DXF, or the error the JS throws (`dxfbin.not_binary` /
/// `dxfbin.cut`). `tolerant` gives what was read of a file cut short (RECOVER).
pub fn binary_dxf_to_text(bytes: &[u8], tolerant: bool) -> Result<BinaryText, JsErr> {
    if !is_binary_dxf(bytes) {
        return Err(JsErr("dxfbin.not_binary".into()));
    }
    let wide = if plausible(bytes, true) {
        true
    } else if plausible(bytes, false) {
        false
    } else {
        !(bytes.get(22).copied() == Some(0) && bytes.get(23).copied() != Some(0))
    };
    let parsed = parse(bytes, wide, tolerant).map_err(|c| {
        let _ = c;
        JsErr("dxfbin.cut".into())
    })?;
    let (version, codepage) = header_info(bytes, &parsed);
    let mut out: Vec<String> = Vec::with_capacity(parsed.codes.len().saturating_mul(2));
    for i in 0..parsed.codes.len() {
        let code = parsed.codes.get(i).copied().unwrap_or(0);
        let s = match parsed.vals.get(i) {
            Some(v) => text_of(bytes, v),
            None => String::new(),
        };
        out.push(code.to_string());
        out.push(s);
    }
    if parsed.cut.is_some() {
        let ended = parsed.codes.last().copied() == Some(0) && out.last().is_some_and(|s| s == "EOF");
        if !ended {
            out.push("0".into());
            out.push("EOF".into());
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    Ok(BinaryText { text, wide, groups: parsed.codes.len(), version, codepage, cut: parsed.cut })
}

fn wrap_i16(v: i64) -> i16 {
    let b = v.to_le_bytes();
    i16::from_le_bytes([*b.first().unwrap_or(&0), *b.get(1).unwrap_or(&0)])
}

fn wrap_i32(v: i64) -> i32 {
    let b = v.to_le_bytes();
    i32::from_le_bytes([*b.first().unwrap_or(&0), *b.get(1).unwrap_or(&0), *b.get(2).unwrap_or(&0), *b.get(3).unwrap_or(&0)])
}

/// `parseInt(raw, 10) || 0` as the 32-bit integer the JS stores (JS's NaN → 0).
fn int_of(raw: &str) -> i64 {
    let x = jsv::parse_int(raw);
    if x.is_finite() { jsv::i32_of(x) } else { 0 }
}
/// `BigInt(raw.trim())`, `0n` when it is not an integer (`asIntN(64)` keeps a wrapped value).
fn big_of(raw: &str) -> i64 {
    raw.trim().parse::<i64>().unwrap_or(0)
}

/// `ASCII DXF text → binary DXF bytes`. Lines that are not a (code, value) pair end the stream (as the text readers
/// stop there). `narrow` writes the 1-byte-code form.
pub fn text_to_binary_dxf(text: &str, narrow: bool) -> Result<Vec<u8>, JsErr> {
    let wide = !narrow;
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for (i, l) in lines.iter_mut().enumerate() {
        if i < last {
            *l = l.strip_suffix('\r').unwrap_or(l);
        }
    }
    let version = acadver_of(text);
    let modern = is_modern(&version);
    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    buf.extend_from_slice(BINARY_DXF_SIGNATURE);
    let mut i = 0usize;
    while i.saturating_add(1) < lines.len() {
        let raw_code = lines.get(i).copied().unwrap_or("");
        let raw = lines.get(i.saturating_add(1)).copied().unwrap_or("");
        let code_f = jsv::parse_int(raw_code);
        if code_f.is_nan() {
            if raw_code.trim().is_empty() {
                break;
            }
            return Err(JsErr("dxfbin.bad_code".into()));
        }
        let code = jsv::i32_of(code_f);
        let code32 = i32::try_from(code).unwrap_or(0);
        if wide {
            buf.extend_from_slice(&wrap_i16(code).to_le_bytes());
        } else if (0..255).contains(&code) {
            buf.push(u8::try_from(code).unwrap_or(0));
        } else {
            buf.push(255);
            buf.extend_from_slice(&wrap_i16(code).to_le_bytes());
        }
        match group_type(code32) {
            GroupType::F64 => {
                let x = jsv::parse_float(raw);
                let x = if x.is_nan() && !raw.to_ascii_lowercase().contains("nan") { 0.0 } else { x };
                buf.extend_from_slice(&x.to_le_bytes());
            }
            GroupType::I16 => buf.extend_from_slice(&wrap_i16(int_of(raw)).to_le_bytes()),
            GroupType::I32 => buf.extend_from_slice(&wrap_i32(int_of(raw)).to_le_bytes()),
            GroupType::I64 => buf.extend_from_slice(&big_of(raw).to_le_bytes()),
            GroupType::Bool => buf.push(u8::from(jsv::parse_int(raw) != 0.0)),
            GroupType::Bin => {
                let hex = raw.trim();
                let len = (hex.len() >> 1).min(255);
                buf.push(u8::try_from(len).unwrap_or(0));
                for k in 0..len {
                    let pair = hex.get(k.saturating_mul(2)..k.saturating_mul(2).saturating_add(2)).unwrap_or("");
                    buf.push(u8::from_str_radix(pair, 16).unwrap_or(0));
                }
            }
            GroupType::Str => {
                let s = if code == 1 || code == 3 || (1000..=1009).contains(&code) { raw.to_string() } else { raw.trim().to_string() };
                if modern || s.is_ascii() {
                    // R2007+ writes the characters as UTF-8; an ASCII string is the same bytes either way
                    for b in s.bytes() {
                        if b == 0 {
                            // the one byte a NUL-terminated string cannot hold: its text escape keeps the value
                            buf.extend_from_slice(b"\\U+0000");
                        } else {
                            buf.push(b);
                        }
                    }
                } else {
                    // an older version: what is not ASCII becomes \U+XXXX
                    let mut out = String::with_capacity(s.len());
                    for ch in s.chars() {
                        let u = u32::from(ch);
                        if u == 0 {
                            out.push_str("\\U+0000");
                        } else if u <= 0x7f {
                            out.push(ch);
                        } else {
                            out.push_str(&format!("\\U+{u:04X}"));
                        }
                    }
                    for b in out.bytes() {
                        buf.push(b);
                    }
                }
                buf.push(0);
            }
        }
        i = i.saturating_add(2);
    }
    Ok(buf)
}

/// The `$ACADVER` value of an ASCII DXF's header (`""` when it names none), from the first 65536 characters.
fn acadver_of(text: &str) -> String {
    let head = text.get(..text.len().min(65536)).unwrap_or(text);
    let mut lines = head.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    while let Some(l) = lines.next() {
        if l == "$ACADVER" {
            let Some(n) = lines.next() else { break };
            if n.trim() != "1" {
                break;
            }
            let Some(v) = lines.next() else { break };
            return v.trim().to_uppercase();
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_types() {
        assert_eq!(group_type(0), GroupType::Str);
        assert_eq!(group_type(10), GroupType::F64);
        assert_eq!(group_type(62), GroupType::I16);
        assert_eq!(group_type(90), GroupType::I32);
        assert_eq!(group_type(160), GroupType::I64);
        assert_eq!(group_type(290), GroupType::Bool);
        assert_eq!(group_type(310), GroupType::Bin);
        assert_eq!(group_type(370), GroupType::I16);
        assert_eq!(group_type(420), GroupType::I32);
        assert_eq!(group_type(1004), GroupType::Bin);
        assert_eq!(group_type(1071), GroupType::I32);
    }

    #[test]
    fn doubles() {
        assert_eq!(double_text(1.0), "1.0");
        assert_eq!(double_text(-0.0), "-0.0");
        assert_eq!(double_text(1.5), "1.5");
        assert_eq!(double_text(f64::NAN), "nan");
        assert_eq!(double_text(f64::INFINITY), "1e999");
        assert_eq!(double_text(f64::NEG_INFINITY), "-1e999");
        let x = 0.1 + 0.2;
        assert_eq!(jsv::parse_float(&double_text(x)), x);
    }

    fn text(version: &str, extra: &str) -> String {
        format!("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\n{version}\n9\n$DWGCODEPAGE\n3\nANSI_1252\n0\nENDSEC\n{extra}0\nEOF\n")
    }

    #[test]
    fn round_trip_wide_and_narrow() {
        for (v, narrow) in [("AC1021", false), ("AC1032", false), ("AC1018", true), ("AC1021", true)] {
            let src = text(v, "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n1.5\n20\n-2.25\n11\n3.0\n21\n4.0\n0\nENDSEC\n");
            let bytes = text_to_binary_dxf(&src, narrow).expect("writes");
            assert!(is_binary_dxf(&bytes));
            let back = binary_dxf_to_text(&bytes, false).expect("reads");
            assert_eq!(back.version, v);
            assert!(!back.wide == narrow);
            // the same groups, in the same order
            let src_pairs: Vec<&str> = src.lines().collect();
            let dst_pairs: Vec<&str> = back.text.lines().collect();
            assert_eq!(src_pairs, dst_pairs);
        }
    }

    #[test]
    fn utf8_and_escapes() {
        let src = text("AC1032", "0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n0.0\n20\n0.0\n40\n2.5\n1\nDétail ⌀20\n0\nENDSEC\n");
        let bytes = text_to_binary_dxf(&src, false).expect("writes");
        assert_eq!(acadver_of(&src), "AC1032");
        assert!(is_modern("AC1032"));
        let back = binary_dxf_to_text(&bytes, false).expect("reads");
        assert!(back.text.contains("Détail ⌀20"), "{}", back.text);
        // 2004: non-ASCII goes out as \U+XXXX, and reads back as the escapes
        let old = text("AC1018", "0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n0.0\n20\n0.0\n40\n2.5\n1\nDétail\n0\nENDSEC\n");
        let bytes = text_to_binary_dxf(&old, false).expect("writes");
        let back = binary_dxf_to_text(&bytes, false).expect("reads");
        assert!(back.text.contains("\\U+00E9"), "{}", back.text);
    }

    #[test]
    fn nul_is_escaped_not_replaced() {
        // the one byte a NUL-terminated binary string cannot hold: written as its text escape, so the value survives
        let src = text("AC1032", "0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n0.0\n20\n0.0\n40\n2.5\n1\nA\0B\n0\nENDSEC\n");
        let bytes = text_to_binary_dxf(&src, false).expect("writes");
        let back = binary_dxf_to_text(&bytes, false).expect("reads");
        assert!(back.text.contains("A\\U+0000B"), "the NUL is escaped, not substituted: {}", back.text);
        assert_eq!(crate::text::decode_text("A\\U+0000B"), "A\0B", "the escape decodes to the NUL again");
        // the older code page path escapes it too (there it is the non-ASCII escape branch)
        let old = text("AC1018", "0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n0.0\n20\n0.0\n40\n2.5\n1\nAé\0B\n0\nENDSEC\n");
        let back = binary_dxf_to_text(&text_to_binary_dxf(&old, false).expect("writes"), false).expect("reads");
        assert!(back.text.contains("A\\U+00E9\\U+0000B"), "{}", back.text);
    }

    #[test]
    fn cut_is_an_error_unless_tolerant() {
        let src = text("AC1021", "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n1.5\n");
        let mut bytes = text_to_binary_dxf(&src, false).expect("writes");
        bytes.truncate(bytes.len().saturating_sub(4));
        assert!(binary_dxf_to_text(&bytes, false).is_err());
        let ok = binary_dxf_to_text(&bytes, true).expect("tolerant");
        assert!(ok.cut.is_some());
        assert!(ok.text.ends_with("EOF\n"));
    }

    #[test]
    fn not_binary() {
        assert!(!is_binary_dxf(b"0\nSECTION\n"));
        assert!(binary_dxf_to_text(b"0\nSECTION\n", false).is_err());
    }
}
