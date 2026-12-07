//! `foreign-lock.js` — the lock files other DWG programs write beside a drawing (0.12.1 ORS2.10): `Plan.dwl` and
//! `Plan.dwl2`. DOM-free and IO-injected, like the reference: the module owns the formats and how a pair is judged, never
//! a folder.
//!
//! Names: the drawing's own name with its `.dwg` ending replaced: `Plan.dwg` → `Plan.dwl` and `Plan.dwl2` (a DXF has no
//! such files).
//!   `.dwl`   a few lines of text: the login name, the computer's name, the time it was opened.
//!   `.dwl2`  a small XML file: `<LockFile>` with elements for the login name, the full name, the machine name and the time.
//!            The reader takes the first element it finds under any of the usual names.
//! Ours carry `<Application>CadCraft</Application>` in the `.dwl2`, so a pair left behind by CadCraft itself (a window
//! closed in a crash) is told apart from another program's and overwritten.

use std::collections::BTreeMap;

/// The text file's extension.
pub const DWL_EXT: &str = ".dwl";
/// The XML file's extension.
pub const DWL2_EXT: &str = ".dwl2";

fn stem(p: &str) -> String {
    if p.len() >= 4 && p.get(p.len().saturating_sub(4)..).is_some_and(|e| e.eq_ignore_ascii_case(".dwg")) {
        p.get(..p.len().saturating_sub(4)).unwrap_or(p).to_string()
    } else {
        p.to_string()
    }
}

/// `…/Plan.dwg` → `…/Plan.dwl`.
pub fn dwl_path_for(path: &str) -> String {
    format!("{}{DWL_EXT}", stem(path))
}
/// `…/Plan.dwg` → `…/Plan.dwl2`.
pub fn dwl2_path_for(path: &str) -> String {
    format!("{}{DWL2_EXT}", stem(path))
}
/// Can this file have the pair? Drawings only (DWG).
pub fn foreign_lockable(name: &str) -> bool {
    name.len() >= 4 && name.get(name.len().saturating_sub(4)..).is_some_and(|e| e.eq_ignore_ascii_case(".dwg"))
}
/// `…/Plan.dwl` or `…/Plan.dwl2` → `…/Plan.dwg`, or None.
pub fn drawing_of_foreign(p: &str) -> Option<String> {
    let lower = p.to_ascii_lowercase();
    let base = if lower.ends_with(DWL2_EXT) {
        p.get(..p.len().saturating_sub(DWL2_EXT.len()))?
    } else if lower.ends_with(DWL_EXT) {
        p.get(..p.len().saturating_sub(DWL_EXT.len()))?
    } else {
        return None;
    };
    if base.is_empty() || base.ends_with('/') || base.ends_with('\\') {
        return None;
    }
    Some(format!("{base}.dwg"))
}

fn clip(s: &str, n: usize) -> String {
    s.chars().map(|c| if (c as u32) < 0x20 { ' ' } else { c }).collect::<String>().trim().chars().take(n).collect()
}

fn text_of(data: &[u8]) -> Option<String> {
    String::from_utf8(data.to_vec()).ok()
}

fn pad(n: u32) -> String {
    format!("{n:02}")
}

/// The civil date of a day count (Howard Hinnant).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::arithmetic_side_effects)]
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::arithmetic_side_effects)]
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { i64::from(m) - 3 } else { i64::from(m) + 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn local_parts(ms: f64, offset_min: i32) -> (i64, u32, u32, u32, u32, u32) {
    let ms = ms.clamp(-8.64e15, 8.64e15);
    let shifted = ms + f64::from(offset_min) * 60_000.0;
    let days = (shifted / 86_400_000.0).floor();
    #[allow(clippy::cast_possible_truncation)]
    let days_i = days as i64;
    let rem = shifted - days * 86_400_000.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rem_i = rem.floor().max(0.0) as i64;
    let (y, mo, d) = civil_from_days(days_i);
    (
        y,
        mo,
        d,
        u32::try_from(rem_i / 3_600_000).unwrap_or(0),
        u32::try_from((rem_i / 60_000) % 60).unwrap_or(0),
        u32::try_from((rem_i / 1000) % 60).unwrap_or(0),
    )
}

/// `new Date(ms).getFullYear() + …` in the local zone `offset_min` (minutes east of UTC), as the reference stamps it.
#[allow(clippy::arithmetic_side_effects)]
pub fn stamp(ms: f64, offset_min: i32) -> String {
    let (y, mo, d, h, mi, s) = local_parts(ms, offset_min);
    format!("{y}-{}-{} {}:{}:{}", pad(mo), pad(d), pad(h), pad(mi), pad(s))
}

/// The fields a `.dwl` carries.
#[derive(Clone, Debug, PartialEq)]
pub struct DwlInfo {
    pub user: String,
    pub computer: String,
    pub when: f64,
}

/// The fields a `.dwl2` carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Dwl2Info {
    pub user: String,
    pub full_name: String,
    pub computer: String,
    pub when: f64,
    pub app: String,
    pub version: String,
}

/// `encodeDwl`.
pub fn encode_dwl(i: &DwlInfo, offset_min: i32) -> String {
    format!("{}\r\n{}\r\n{}\r\n", clip(&i.user, 120), clip(&i.computer, 120), stamp(i.when, offset_min))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// `encodeDwl2`.
pub fn encode_dwl2(i: &Dwl2Info, offset_min: i32) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<LockFile>\r\n");
    out.push_str(&format!("  <LoginName>{}</LoginName>\r\n", xml(&clip(&i.user, 120))));
    out.push_str(&format!("  <FullName>{}</FullName>\r\n", xml(&clip(if i.full_name.is_empty() { &i.user } else { &i.full_name }, 120))));
    out.push_str(&format!("  <MachineName>{}</MachineName>\r\n", xml(&clip(&i.computer, 120))));
    out.push_str(&format!("  <LockedTime>{}</LockedTime>\r\n", xml(&stamp(i.when, offset_min))));
    out.push_str(&format!("  <Application>{}</Application>\r\n", xml(&clip(&i.app, 60))));
    if !i.version.is_empty() {
        out.push_str(&format!("  <Version>{}</Version>\r\n", xml(&clip(&i.version, 30))));
    }
    out.push_str("</LockFile>\r\n");
    out
}

fn date_only(s: &str) -> Option<(i64, u32, u32)> {
    let b = s.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let num = |a: usize, z: usize| -> Option<i64> { s.get(a..z)?.parse().ok() };
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, u32::try_from(mo).ok()?, u32::try_from(d).ok()?))
}

#[allow(clippy::cast_precision_loss)]
#[allow(clippy::arithmetic_side_effects)]
fn iso_epoch(s: &str, offset_min: i32) -> Option<f64> {
    let (y, mo, d) = date_only(s)?;
    let mut rest = s.get(10..).unwrap_or("").trim();
    if rest.is_empty() {
        return Some((days_from_civil(y, mo, d) * 86_400_000) as f64);
    }
    rest = rest.trim_start_matches(['T', ' ']);
    let mut zone: Option<i32> = None;
    if let Some(r) = rest.strip_suffix('Z').or_else(|| rest.strip_suffix('z')) {
        rest = r;
        zone = Some(0);
    } else {
        let b = rest.as_bytes();
        let mut at = None;
        for (i, c) in b.iter().enumerate().rev() {
            if (*c == b'+' || *c == b'-') && i > 5 {
                at = Some(i);
                break;
            }
        }
        if let Some(i) = at {
            let z = rest.get(i..).unwrap_or("");
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let mut h = 0i32;
            let mut m = 0i32;
            if let Some((hh, mm)) = z.trim_start_matches(['+', '-']).split_once(':') {
                h = hh.parse().ok()?;
                m = mm.parse().ok()?;
            } else if z.len() == 5 {
                h = z.get(1..3)?.parse().ok()?;
                m = z.get(3..5)?.parse().ok()?;
            }
            zone = Some(sign * (h * 60 + m));
            rest = rest.get(..i).unwrap_or("");
        }
    }
    let parts: Vec<&str> = rest.split(':').collect();
    let h: i64 = parts.first()?.parse().ok()?;
    let mi: i64 = parts.get(1).unwrap_or(&"0").parse().ok()?;
    let sec: f64 = parts.get(2).copied().unwrap_or("0").parse().ok()?;
    let ms = (days_from_civil(y, mo, d) * 86_400_000) as f64 + (h * 3_600_000 + mi * 60_000) as f64 + sec * 1000.0
        - f64::from(zone.unwrap_or(offset_min)) * 60_000.0;
    if ms.is_finite() { Some(ms) } else { None }
}

/// A time written as text by some program → ms, or None. ISO forms first (a zone in the text wins), then the
/// day/month/year and month/day/year forms with a clock, read in the local zone.
#[allow(clippy::arithmetic_side_effects)]
pub fn time_of(text: &str, offset_min: i32) -> Option<f64> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(ms) = iso_epoch(s, offset_min) {
        return Some(ms);
    }
    let mut parts = s.split([',', ' ']).filter(|p| !p.is_empty());
    let date = parts.next()?;
    let clock = parts.next()?;
    let ampm = parts.next();
    let nums: Vec<i64> = date.split(['/', '.', '-']).filter_map(|p| p.parse().ok()).collect();
    if nums.len() != 3 {
        return None;
    }
    let (a, b, c) = (nums.first().copied()?, nums.get(1).copied()?, nums.get(2).copied()?);
    let (y, mo, d) = if a > 31 {
        (a, b, c)
    } else if c > 31 {
        if a > 12 { (c, b, a) } else { (c, a, b) }
    } else {
        (c, a, b)
    };
    let mut ts = clock.split(':');
    let mut h: i64 = ts.next()?.parse().ok()?;
    let mi: i64 = ts.next().unwrap_or("0").parse().ok()?;
    let sec: i64 = ts.next().unwrap_or("0").parse().ok()?;
    if let Some(ap) = ampm {
        if ap.eq_ignore_ascii_case("pm") {
            h = h % 12 + 12;
        } else if ap.eq_ignore_ascii_case("am") {
            h %= 12;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let ms = (days_from_civil(y, u32::try_from(mo).ok()?, u32::try_from(d).ok()?) * 86_400_000) as f64
        + (h * 3_600_000 + mi * 60_000 + sec * 1000) as f64
        - f64::from(offset_min) * 60_000.0;
    Some(ms)
}

/// A `.dwl` as read.
#[derive(Clone, Debug, PartialEq)]
pub struct Dwl {
    pub user: String,
    pub computer: String,
    pub when_text: String,
    pub when: Option<f64>,
}

/// `parseDwl`.
pub fn parse_dwl(data: &[u8], offset_min: i32) -> Option<Dwl> {
    let text = text_of(data)?;
    if text.len() > 4000 {
        return None;
    }
    let lines: Vec<String> = text.split(['\r', '\n']).map(|l| l.replace('\0', "").trim().to_string()).filter(|l| !l.is_empty()).collect();
    let first = lines.first()?;
    let when_text = lines.get(2).cloned().unwrap_or_default();
    Some(Dwl {
        user: clip(first, 120),
        computer: clip(lines.get(1).map(String::as_str).unwrap_or(""), 120),
        when: time_of(&when_text, offset_min),
        when_text: clip(&when_text, 80),
    })
}

fn unxml(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// A `.dwl2` as read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dwl2 {
    pub user: String,
    pub full_name: String,
    pub computer: String,
    pub when_text: String,
    pub when: Option<f64>,
    pub app: String,
    pub version: String,
}

/// `parseDwl2`: the first element under any of the usual names wins.
pub fn parse_dwl2(data: &[u8], offset_min: i32) -> Option<Dwl2> {
    let text = text_of(data)?;
    if text.len() > 20_000 || !text.contains('<') {
        return None;
    }
    let mut all: BTreeMap<String, String> = BTreeMap::new();
    let mut from = 0usize;
    while let Some(i) = text.get(from..).and_then(|r| r.find('<')).map(|k| k.saturating_add(from)) {
        let rest = text.get(i.saturating_add(1)..).unwrap_or("");
        if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
            from = i.saturating_add(1);
            continue;
        }
        let name_len = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.' || *c == '-').count();
        let name = rest.get(..name_len).unwrap_or("");
        if name.is_empty() {
            from = i.saturating_add(1);
            continue;
        }
        let Some(gt) = rest.find('>') else { break };
        let body_start = i.saturating_add(1).saturating_add(gt).saturating_add(1);
        let close = format!("</{name}");
        let Some(rel) = text.get(body_start..).and_then(|r| r.find(&close)) else {
            from = body_start;
            continue;
        };
        let body = text.get(body_start..body_start.saturating_add(rel)).unwrap_or("");
        if !body.contains('<') {
            all.entry(name.to_ascii_lowercase()).or_insert_with(|| unxml(body).trim().to_string());
            from = body_start.saturating_add(rel).saturating_add(close.len());
        } else {
            from = body_start;
        }
    }
    if all.is_empty() {
        return None;
    }
    let first = |names: &[&str]| -> String {
        for n in names {
            if let Some(v) = all.get(&n.to_ascii_lowercase()).filter(|v| !v.is_empty()) {
                return v.clone();
            }
        }
        String::new()
    };
    let user = first(&["LoginName", "UserName", "User", "Login", "Owner"]);
    let full_name = first(&["FullName", "DisplayName", "Name"]);
    let computer = first(&["MachineName", "ComputerName", "Machine", "Computer", "NodeName", "Node", "Host", "HostName"]);
    let when_text = {
        let d = first(&["Date"]);
        let t = first(&["Time"]);
        if !d.is_empty() && !t.is_empty() {
            format!("{d} {t}")
        } else {
            first(&["LockedTime", "LockTime", "DateTime", "Timestamp", "Opened", "Created"])
        }
    };
    if user.is_empty() && full_name.is_empty() && computer.is_empty() {
        return None;
    }
    Some(Dwl2 {
        user: clip(if user.is_empty() { &full_name } else { &user }, 120),
        full_name: clip(&full_name, 120),
        computer: clip(&computer, 120),
        when: time_of(&when_text, offset_min),
        when_text: clip(&when_text, 80),
        app: clip(&first(&["Application", "App", "Program"]), 60),
        version: clip(&first(&["Version"]), 30),
    })
}

/// What the pair means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judgement {
    pub state: &'static str,
    pub who: String,
    pub computer: Option<String>,
    pub since: Option<i64>,
    pub app: String,
    pub files: Vec<&'static str>,
}

/// `judgeForeign({dwl, dwl2})`.
#[allow(clippy::cast_possible_truncation)]
pub fn judge_foreign(dwl: Option<&[u8]>, dwl2: Option<&[u8]>, offset_min: i32) -> Judgement {
    let mut files: Vec<&'static str> = Vec::new();
    if dwl.is_some_and(|d| !d.is_empty()) {
        files.push(DWL_EXT);
    }
    if dwl2.is_some_and(|d| !d.is_empty()) {
        files.push(DWL2_EXT);
    }
    let blank = Judgement { state: "none", who: String::new(), computer: None, since: None, app: String::new(), files: files.clone() };
    if files.is_empty() {
        return blank;
    }
    let a = dwl2.and_then(|d| parse_dwl2(d, offset_min));
    let b = dwl.and_then(|d| parse_dwl(d, offset_min));
    if let Some(a) = &a
        && a.app.eq_ignore_ascii_case("cadcraft")
    {
        return Judgement {
            state: "ours",
            who: a.user.clone(),
            computer: Some(a.computer.clone()).filter(|c| !c.is_empty()),
            since: a.when.map(|w| w as i64),
            app: a.app.clone(),
            files,
        };
    }
    let info: Option<(&str, &str, Option<f64>, &str)> = match (&a, &b) {
        (Some(a), _) => Some((&a.user, &a.computer, a.when, &a.app)),
        (None, Some(b)) => Some((&b.user, &b.computer, b.when, "")),
        _ => None,
    };
    match info {
        None => Judgement { state: "unreadable", ..blank },
        Some((user, computer, when, app)) => Judgement {
            state: "other",
            who: if user.is_empty() { a.as_ref().map(|a| a.full_name.clone()).unwrap_or_default() } else { user.to_string() },
            computer: Some(computer.to_string()).filter(|c| !c.is_empty()),
            since: when.map(|w| w as i64),
            app: app.to_string(),
            files,
        },
    }
}

/// The file calls the locks make.
pub trait LockIo {
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    fn write(&mut self, path: &str, text: &str);
    fn remove(&mut self, path: &str) -> bool {
        let _ = path;
        false
    }
}

/// Who this copy of the app is.
#[derive(Clone, Debug, Default)]
pub struct Me {
    pub who: String,
    pub full_name: String,
    pub computer: String,
    pub app: String,
    pub version: String,
}

/// The pair's keeper: takes, refreshes and gives back locks through [`LockIo`].
pub struct ForeignLocks<I: LockIo> {
    io: I,
    me: Me,
    /// ms since 1970 (the host's clock)
    now: f64,
    offset_min: i32,
    mine: Vec<String>,
}

/// What `take` answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub ok: bool,
    pub state: &'static str,
    pub replaced: &'static str,
    pub who: String,
    pub computer: Option<String>,
    pub since: Option<i64>,
    pub app: String,
}

impl<I: LockIo> ForeignLocks<I> {
    pub fn new(io: I, me: Me, now: f64, offset_min: i32) -> Self {
        ForeignLocks { io, me, now, offset_min, mine: Vec::new() }
    }
    pub fn set_now(&mut self, now: f64) {
        self.now = now;
    }
    pub fn holds(&self, path: &str) -> bool {
        self.mine.iter().any(|p| p == path)
    }
    pub fn held(&self) -> Vec<String> {
        self.mine.clone()
    }
    fn read_pair(&self, path: &str) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        (self.io.read(&dwl_path_for(path)), self.io.read(&dwl2_path_for(path)))
    }
    fn judge(&self, path: &str) -> Judgement {
        let (a, b) = self.read_pair(path);
        judge_foreign(a.as_deref(), b.as_deref(), self.offset_min)
    }

    /// Whose is it? Reads only.
    pub fn look(&self, path: &str) -> Judgement {
        self.judge(path)
    }

    /// Make the pair ours. Another program's pair is left alone (ok false) unless `force`.
    pub fn take(&mut self, path: &str, force: bool) -> Taken {
        let had = self.judge(path);
        if had.state == "other" || had.state == "unreadable" {
            if !force {
                return Taken {
                    ok: false,
                    state: had.state,
                    replaced: had.state,
                    who: had.who,
                    computer: had.computer,
                    since: had.since,
                    app: had.app,
                };
            }
            self.mine.retain(|p| p != path);
            return Taken {
                ok: true,
                state: "kept",
                replaced: had.state,
                who: had.who,
                computer: had.computer,
                since: had.since,
                app: had.app,
            };
        }
        let info = DwlInfo { user: self.me.who.clone(), computer: self.me.computer.clone(), when: self.now };
        let info2 = Dwl2Info {
            user: self.me.who.clone(),
            full_name: if self.me.full_name.is_empty() { self.me.who.clone() } else { self.me.full_name.clone() },
            computer: self.me.computer.clone(),
            when: self.now,
            app: if self.me.app.is_empty() { "CadCraft".into() } else { self.me.app.clone() },
            version: self.me.version.clone(),
        };
        let dwl = encode_dwl(&info, self.offset_min);
        let dwl2 = encode_dwl2(&info2, self.offset_min);
        self.io.write(&dwl_path_for(path), &dwl);
        self.io.write(&dwl2_path_for(path), &dwl2);
        if !self.holds(path) {
            self.mine.push(path.to_string());
        }
        Taken { ok: true, state: "mine", replaced: had.state, who: had.who, computer: had.computer, since: had.since, app: had.app }
    }

    /// Give the pair back, if it is still ours.
    pub fn release(&mut self, path: &str) -> bool {
        if !self.holds(path) {
            return false;
        }
        self.mine.retain(|p| p != path);
        if self.judge(path).state != "ours" {
            return false;
        }
        let _ = self.io.remove(&dwl_path_for(path));
        let _ = self.io.remove(&dwl2_path_for(path));
        true
    }

    /// The window is going away: remove without reading first, only paths this window holds.
    pub fn release_all_now(&mut self) -> usize {
        let paths = std::mem::take(&mut self.mine);
        let mut n = 0usize;
        for p in paths {
            let _ = self.io.remove(&dwl_path_for(&p));
            let _ = self.io.remove(&dwl2_path_for(&p));
            n = n.saturating_add(1);
        }
        n
    }

    /// Give back the pairs of drawings that are no longer open. → the paths released.
    pub fn sweep(&mut self, open: &[String]) -> Vec<String> {
        let gone: Vec<String> = self.mine.iter().filter(|p| !open.contains(p)).cloned().collect();
        for p in &gone {
            let _ = self.release(p);
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MemIo {
        files: BTreeMap<String, Vec<u8>>,
        removed: usize,
    }
    impl LockIo for MemIo {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            self.files.get(path).cloned()
        }
        fn write(&mut self, path: &str, text: &str) {
            self.files.insert(path.to_string(), text.as_bytes().to_vec());
        }
        fn remove(&mut self, path: &str) -> bool {
            self.removed = self.removed.saturating_add(1);
            self.files.remove(path).is_some()
        }
    }

    #[test]
    fn the_names_replace_only_a_dwg_ending() {
        assert_eq!(dwl_path_for("C:/A/Plan.dwg"), "C:/A/Plan.dwl");
        assert_eq!(dwl2_path_for("A/Plan.DWG"), "A/Plan.dwl2");
        assert_eq!(dwl_path_for("A/Plan.dxf"), "A/Plan.dxf.dwl");
        assert_eq!(drawing_of_foreign("A/Plan.dwl2").as_deref(), Some("A/Plan.dwg"));
        assert!(foreign_lockable("Plan.dwg") && !foreign_lockable("Plan.dxf"));
    }

    #[test]
    fn the_pair_round_trips_and_is_judged() {
        let offset = 180;
        let when = 1_796_454_489_000.0; // 2026-12-05 10:08:09 at UTC+3
        let dwl = encode_dwl(&DwlInfo { user: "Ada Park".into(), computer: "DRAFT-07".into(), when }, offset);
        assert_eq!(dwl, "Ada Park\r\nDRAFT-07\r\n2026-12-05 10:08:09\r\n");
        let dwl2 = encode_dwl2(
            &Dwl2Info {
                user: "Ada Park".into(),
                full_name: "Ada P.".into(),
                computer: "DRAFT-07".into(),
                when,
                app: "CadCraft".into(),
                version: "0.12.1".into(),
            },
            offset,
        );
        assert!(dwl2.contains("<Application>CadCraft</Application>"));
        let j = judge_foreign(Some(dwl.as_bytes()), Some(dwl2.as_bytes()), offset);
        assert_eq!(j.state, "ours");
        assert_eq!(j.who, "Ada Park");
        assert_eq!(j.files, [".dwl", ".dwl2"]);
        let foreign = b"<LockFile><LoginName>Bob</LoginName><MachineName>PC</MachineName><LockedTime>2026-12-05 10:08:09</LockedTime><Application>AutoCAD</Application></LockFile>";
        let j = judge_foreign(None, Some(foreign), offset);
        assert_eq!(j.state, "other");
        assert_eq!(j.who, "Bob");
        assert_eq!(j.since, Some(1_796_454_489_000));
        assert_eq!(judge_foreign(None, Some(b"x"), offset).state, "unreadable");
        assert_eq!(judge_foreign(Some(b"x"), None, offset).state, "other");
        assert_eq!(judge_foreign(None, None, offset).state, "none");
    }

    #[test]
    fn a_foreign_pair_is_not_taken_without_force_and_force_leaves_it() {
        let mut io = MemIo::default();
        io.files.insert("Plan.dwl".into(), b"Bob\r\nPC\r\n2026-12-05 10:08:09\r\n".to_vec());
        io.files.insert("Plan.dwl2".into(), b"<LockFile><LoginName>Bob</LoginName><Application>AutoCAD</Application></LockFile>".to_vec());
        let me = Me { who: "Ada".into(), computer: "DRAFT-07".into(), app: "CadCraft".into(), version: "0.12.1".into(), ..Me::default() };
        let mut l = ForeignLocks::new(io, me, 1_796_454_489_000.0, 180);
        assert_eq!(l.look("Plan.dwg").state, "other");
        let t = l.take("Plan.dwg", false);
        assert!(!t.ok && t.state == "other");
        assert!(!l.holds("Plan.dwg"));
        let t = l.take("Plan.dwg", true);
        assert!(t.ok && t.state == "kept");
        assert!(!l.holds("Plan.dwg"));
        assert_eq!(l.look("Plan.dwg").state, "other");
    }

    #[test]
    fn taking_ours_and_giving_it_back() {
        let io = MemIo::default();
        let me = Me { who: "Ada".into(), computer: "DRAFT-07".into(), app: "CadCraft".into(), version: "0.12.1".into(), ..Me::default() };
        let mut l = ForeignLocks::new(io, me, 1_796_454_489_000.0, 180);
        let t = l.take("Plan.dwg", false);
        assert!(t.ok && t.state == "mine");
        assert!(l.holds("Plan.dwg"));
        assert_eq!(l.look("Plan.dwg").state, "ours");
        assert!(l.release("Plan.dwg"));
        assert!(!l.holds("Plan.dwg"));
        assert_eq!(l.look("Plan.dwg").state, "none");
        assert!(!l.release("Plan.dwg"));
    }
}
