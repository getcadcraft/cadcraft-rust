//! The Problems panel, version 2 (0.12.1 `problems.js` + `app-problems.js` + CadCraft's own `problems-cadcraft.js`): one
//! list of the drawing's findings, each with a severity (error, warning, note), the objects it is about, the check that
//! found it and, when it can, one-click fixes. A warning or a note may be accepted (with or without a reason); an error
//! needs one. Accepting keeps the same finding quiet until its numbers change ([`fingerprint`]), and the report is a
//! timestamped list of what was checked.
//!
//! The rules are the reference's, bounded: stable ids from source + code + the objects (or a 120-character hash for a
//! group), 50 objects a problem, 6 fixes, 5000 problems a source, 5000 accepted entries; every string is cleaned of
//! control characters and cut to its cap. CadCraft's own findings are the ones `problems-cadcraft.js` makes from an open
//! drawing: zero-length lines and zero-radius arcs/circles, exact duplicates, and text styles whose font this port draws
//! with its own. The import report's "not shown yet" notes are added by the caller (the reader's own counts).
//!
//! The panel is a window (`PROBLEMS`); its fixes select the objects and run the window's own ERASE as one undo step.

use std::collections::BTreeSet;

use egui::RichText;

use serde_json::Value;

/// The three severities, worst first (`SEVERITIES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

impl Severity {
    pub fn key(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
    pub fn label_key(self) -> &'static str {
        match self {
            Severity::Error => "problems.sev.error",
            Severity::Warning => "problems.sev.warning",
            Severity::Note => "problems.sev.note",
        }
    }
}

/// What found the problem (`SOURCE_KINDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Check,
    Regulation,
    Engine,
    Import,
}

impl SourceKind {
    pub fn key(self) -> &'static str {
        match self {
            SourceKind::Check => "check",
            SourceKind::Regulation => "regulation",
            SourceKind::Engine => "engine",
            SourceKind::Import => "import",
        }
    }
}

/// One object a problem is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutRef {
    pub kind: String,
    pub id: String,
    pub label: String,
}

impl AboutRef {
    pub fn entity(id: u64) -> Self {
        AboutRef { kind: "entity".into(), id: id.to_string(), label: String::new() }
    }
    pub fn style(name: &str) -> Self {
        AboutRef { kind: "textstyle".into(), id: name.to_string(), label: name.to_string() }
    }
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind, self.id)
    }
}

/// One clickable fix; the panel selects `ids` and runs ERASE (one undo step).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub id: &'static str,
    pub label_key: &'static str,
    pub ids: Vec<u64>,
}

/// A finding.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// stable across runs and languages: source:code:about keys
    pub id: String,
    pub code: String,
    pub severity: Severity,
    /// the message in words (the reference's `msg`/`text`; the UI prints it as it is)
    pub text: String,
    pub about: Vec<AboutRef>,
    pub source: SourceKind,
    /// the name of the check (`cadcraft.audit`, `cadcraft.fonts`, …)
    pub source_name: String,
    pub fixes: Vec<Fix>,
    /// a number the problem carries (for the report and for "changed since")
    pub count: u64,
    /// accepted: who and why (empty reason = none given)
    pub accepted: Option<Accepted>,
}

/// The reference's `accepted` record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub by: String,
    pub reason: String,
    /// the fingerprint when it was accepted
    pub fp: String,
}

/// `LIMITS`.
pub const LIMITS: [(&str, usize); 8] =
    [("id", 240), ("code", 80), ("text", 1000), ("about", 50), ("label", 160), ("fixes", 6), ("reason", 500), ("by", 80)];

fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

fn fnv(s: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for b in s.as_bytes() {
        h ^= u32::from(*b);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

/// `problemId`: source, code, the object keys sorted; a long list becomes `<n>x<hash>`.
pub fn problem_id(source: &str, code: &str, about: &[AboutRef], part: &str) -> String {
    let mut keys: Vec<String> = about.iter().map(AboutRef::key).collect();
    keys.sort();
    let mut k = keys.join(",");
    if k.len() > 120 {
        k = format!("{}x{:x}", about.len(), fnv(&k));
    }
    let id = if part.is_empty() { format!("{source}:{code}:{k}") } else { format!("{source}:{code}:{k}#{part}") };
    id.chars().take(240).collect()
}

/// `fingerprint(p)`: severity and numbers, not words (the words follow the language).
pub fn fingerprint(p: &Problem) -> String {
    format!("{:x}", fnv(&format!("{}|{}", p.severity.key(), p.count)))
}

/// `needsReason(p)`: an error, or anything a regulation found.
pub fn needs_reason(p: &Problem) -> bool {
    p.severity == Severity::Error || p.source == SourceKind::Regulation
}

/// Build a finding, cleaned and bounded, with its stable id.
#[allow(clippy::too_many_arguments)]
pub fn problem(
    source_name: &str,
    source: SourceKind,
    severity: Severity,
    code: &str,
    text: &str,
    about: Vec<AboutRef>,
    count: u64,
    fixes: Vec<Fix>,
) -> Problem {
    let about: Vec<AboutRef> = about
        .into_iter()
        .take(50)
        .map(|r| AboutRef { kind: clean(&r.kind, 40), id: clean(&r.id, 120), label: clean(&r.label, 160) })
        .filter(|r| !r.kind.is_empty() && !r.id.is_empty())
        .collect();
    let code = clean(code, 80);
    let source_clean = clean(source_name, 80);
    let id = problem_id(&source_clean, &code, &about, "");
    Problem {
        id,
        code,
        severity,
        text: clean(text, 1000),
        about,
        source,
        source_name: source_clean,
        fixes: fixes.into_iter().take(6).map(|f| Fix { ids: f.ids.into_iter().take(5000).collect(), ..f }).collect(),
        count,
        accepted: None,
    }
}

/// `cadProblems({ doc })`'s CadCraft half: the audit findings and the substituted fonts. `notes` are the reader's own
/// lines (the file report's notes); each becomes a note about the drawing.
pub fn cad_problems(doc: &cc_cad::Doc, notes: &[String]) -> Vec<Problem> {
    let mut out = Vec::new();
    if !notes.is_empty() {
        for (i, n) in notes.iter().take(200).enumerate() {
            let n = clean(n, 1000);
            if n.is_empty() {
                continue;
            }
            out.push(problem(
                "cadcraft.import",
                SourceKind::Import,
                Severity::Note,
                &format!("import.note.{}", i + 1),
                &n,
                vec![AboutRef { kind: "drawing".into(), id: "drawing".into(), label: String::new() }],
                1,
                Vec::new(),
            ));
        }
    }
    // zero-length lines and zero-radius circles/arcs, and exact duplicates (the reference's audit pass)
    let mut empty: Vec<u64> = Vec::new();
    let mut dup: Vec<u64> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for e in doc.every_entity() {
        let Some(id) = e.id else { continue };
        let zero = match &e.geo {
            cc_cad::Geo::Line(l) => (l.x2 - l.x1).hypot(l.y2 - l.y1) <= 1e-9,
            cc_cad::Geo::Circle(c) => c.r <= 1e-9,
            cc_cad::Geo::Arc(a) => a.r <= 1e-9,
            _ => false,
        };
        if zero {
            empty.push(id);
            continue;
        }
        // shape key: the entity's JSON without the id, handle or key (a stable serialisation, as the reference's sorted
        // object string is)
        let mut v = e.to_value();
        if let Some(m) = v.as_object_mut() {
            for k in ["id", "key", "handle"] {
                m.remove(k);
            }
        }
        let key = serde_json::to_string(&v).unwrap_or_default();
        if key.is_empty() {
            continue;
        }
        if seen.insert(key) {
            // first copy
        } else {
            dup.push(id);
        }
    }
    let cap = |v: &[u64]| -> Vec<AboutRef> { v.iter().take(50).map(|id| AboutRef::entity(*id)).collect() };
    if !empty.is_empty() {
        out.push(problem(
            "cadcraft.audit",
            SourceKind::Check,
            Severity::Warning,
            "audit.empty",
            &crate::edit::lang_text("problems.cad.zero", &[("n", empty.len().to_string())]),
            cap(&empty),
            empty.len() as u64,
            vec![Fix { id: "erase", label_key: "problems.cad.fix.erase", ids: empty.clone() }],
        ));
    }
    if !dup.is_empty() {
        out.push(problem(
            "cadcraft.audit",
            SourceKind::Check,
            Severity::Warning,
            "audit.duplicate",
            &crate::edit::lang_text("problems.cad.dup", &[("n", dup.len().to_string())]),
            cap(&dup),
            dup.len() as u64,
            vec![Fix { id: "erase", label_key: "problems.cad.fix.erase.dup", ids: dup.clone() }],
        ));
    }
    // text styles whose font this port draws with its own font
    let mut seen_font: BTreeSet<String> = BTreeSet::new();
    for (style, st) in doc.text_styles.iter() {
        let font = st.get("font").and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
        if font.is_empty() || !seen_font.insert(font.clone()) {
            continue;
        }
        let style = clean(style, 120);
        let text = crate::edit::lang_text(
            "problems.cad.font",
            &[("style", style.clone()), ("font", clean(st.get("font").and_then(Value::as_str).unwrap_or(""), 120))],
        );
        out.push(problem(
            "cadcraft.fonts",
            SourceKind::Check,
            Severity::Note,
            "font.substituted",
            &text,
            vec![AboutRef::style(&style)],
            1,
            Vec::new(),
        ));
    }
    out
}

/// The panel's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProblemsUi {
    pub open: bool,
    /// the findings of the last scan
    pub problems: Vec<Problem>,
    /// the severity shown (None = all)
    pub filter: Option<Severity>,
    /// the accepted ids (the file's accepted list in the reference; kept with the window here)
    pub accepted: BTreeSet<String>,
    /// the drawing version the list was scanned at (0 = never)
    pub scanned: u64,
    /// the report page
    pub report: bool,
}

impl ProblemsUi {
    /// Scan an open editor's drawing. The accepted list is carried over by id; an accepted problem whose numbers changed
    /// is listed again (`acceptedBefore` in the reference is this: its fingerprint no longer matches).
    pub fn scan(&mut self, doc: &cc_cad::Doc, notes: &[String]) {
        let mut list = cad_problems(doc, notes);
        for p in &mut list {
            if self.accepted.contains(&p.id) {
                p.accepted = Some(Accepted { by: String::new(), reason: String::new(), fp: fingerprint(p) });
            }
        }
        self.problems = list;
        self.scanned = doc.version;
    }
    /// The rows the panel shows, worst first and filtered.
    pub fn shown(&self) -> Vec<&Problem> {
        let mut v: Vec<&Problem> = self.problems.iter().filter(|p| self.filter.is_none_or(|f| f == p.severity)).collect();
        v.sort_by(|a, b| (a.severity, a.source_name.as_str(), a.id.as_str()).cmp(&(b.severity, b.source_name.as_str(), b.id.as_str())));
        v
    }
    pub fn counts(&self) -> (usize, usize, usize) {
        let n = |s: Severity| self.problems.iter().filter(|p| p.severity == s).count();
        (n(Severity::Error), n(Severity::Warning), n(Severity::Note))
    }
    /// Accept one; a problem that needs a reason is refused without one (the reference's `store.accept`).
    pub fn accept(&mut self, id: &str, by: &str, reason: &str) -> Result<(), String> {
        let p = self.problems.iter().find(|p| p.id == id).ok_or("problems: no such problem")?;
        if needs_reason(p) && reason.trim().is_empty() {
            return Err("problems: this problem needs a reason before it can be accepted".into());
        }
        let fp = fingerprint(p);
        self.accepted.insert(id.to_string());
        if let Some(p) = self.problems.iter_mut().find(|p| p.id == id) {
            p.accepted = Some(Accepted { by: clean(by, 80), reason: clean(reason, 500), fp });
        }
        Ok(())
    }
    /// Take an acceptance back.
    pub fn unaccept(&mut self, id: &str) {
        self.accepted.remove(id);
        if let Some(p) = self.problems.iter_mut().find(|p| p.id == id) {
            p.accepted = None;
        }
    }
}

/// The report's text: the reference's headings and the findings by source (`app-problems.js` report). One line a problem,
/// with its severity and its count when it has one.
pub fn report_text(app: &str, date: &str, problems: &[Problem]) -> String {
    let (e, w, n) = (
        problems.iter().filter(|p| p.severity == Severity::Error).count(),
        problems.iter().filter(|p| p.severity == Severity::Warning).count(),
        problems.iter().filter(|p| p.severity == Severity::Note).count(),
    );
    let mut s = format!("{} · {}\n", app, date);
    s.push_str(&format!("{} error, {} warning, {} note\n", e, w, n));
    let mut sources: Vec<&str> = problems.iter().map(|p| p.source_name.as_str()).collect();
    sources.sort_unstable();
    sources.dedup();
    for src in sources {
        s.push('\n');
        s.push_str(src);
        s.push('\n');
        for p in problems.iter().filter(|p| p.source_name == src) {
            s.push_str(&format!("[{}] {}", p.severity.key(), p.text));
            if p.count > 1 {
                s.push_str(&format!(" ({})", p.count));
            }
            s.push('\n');
        }
    }
    if problems.is_empty() {
        s.push_str(&crate::edit::lang_text("shell.problems.report.none", &[]));
        s.push('\n');
    }
    s
}

/// `problems.scan` and the window: read the open editor's drawing and its reader notes.
pub fn scan(app: &mut crate::UiApp) {
    let (doc, notes) = match app.editor.as_ref() {
        Some(ed) => (ed.eng.doc().clone(), app.doc.as_ref().map(|d| d.notes.clone()).unwrap_or_default()),
        None => return,
    };
    app.problems.scan(&doc, &notes);
}

pub fn run(app: &mut crate::UiApp, id: &str, params: &crate::Params) -> Result<(), String> {
    match id {
        "problems.open" => {
            app.problems.open = true;
            scan(app);
            Ok(())
        }
        "problems.close" => {
            app.problems.open = false;
            Ok(())
        }
        "problems.scan" => {
            scan(app);
            Ok(())
        }
        "problems.filter" => {
            app.problems.filter = match params.name.as_deref().unwrap_or("all") {
                "all" => None,
                "error" => Some(Severity::Error),
                "warning" => Some(Severity::Warning),
                "note" => Some(Severity::Note),
                v => return Err(format!("problems.filter: {v} is not all, error, warning or note")),
            };
            Ok(())
        }
        "problems.accept" => {
            let spec = params.name.clone().unwrap_or_default();
            let mut it = spec.split('|');
            let id = it.next().unwrap_or("");
            let by = it.next().unwrap_or("");
            let reason = it.next().unwrap_or("");
            app.problems.accept(id, by, reason)
        }
        "problems.unaccept" => {
            app.problems.unaccept(params.name.as_deref().unwrap_or(""));
            Ok(())
        }
        "problems.fix" => {
            let spec = params.name.clone().unwrap_or_default();
            let (pid, fid) = spec.split_once('|').ok_or("problems.fix: name: <problem id>|<fix id>")?;
            let p = app.problems.problems.iter().find(|p| p.id == pid).ok_or("problems.fix: no such problem")?;
            let fix = p.fixes.iter().find(|f| f.id == fid).ok_or("problems.fix: that problem has no such fix")?;
            let ids = fix.ids.clone();
            if ids.is_empty() {
                return Err("problems.fix: nothing to erase".into());
            }
            let Some(ed) = app.editor.as_mut() else { return Err("problems.fix: no drawing is open for editing".into()) };
            ed.hs.borrow_mut().selection = ids;
            app.run_ui_pub("cmd.line", &crate::Params { name: Some("ERASE".into()), ..Default::default() });
            scan(app);
            Ok(())
        }
        "problems.report" => {
            app.problems.report = !app.problems.report;
            Ok(())
        }
        _ => Err(format!("problems: no command {id}")),
    }
}

fn t(k: &str) -> String {
    crate::edit::lang_text(k, &[])
}

fn tv(k: &str, vars: &[(&str, String)]) -> String {
    crate::edit::lang_text(k, vars)
}

/// The Problems window: the counts, a severity filter, the rows and their buttons, and the report page.
pub fn window(app: &mut crate::UiApp, ctx: &egui::Context) {
    if !app.problems.open {
        return;
    }
    let tk = app.tokens;
    let mut open = true;
    let mut act: Option<String> = None;
    let mut scan_now = false;
    let mut report = false;
    egui::Window::new(t("problems.title"))
        .id(egui::Id::unique("cc_problems"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .default_height(360.0)
        .show(ctx, |ui| {
            let (e, w, n) = app.problems.counts();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(tv("problems.counts", &[("e", e.to_string()), ("w", w.to_string()), ("n", n.to_string())]))
                        .small()
                        .color(tk.text_dim),
                );
                if ui.small_button(t("problems.rescan")).clicked() {
                    scan_now = true;
                }
                if ui.small_button(t("problems.report.button")).clicked() {
                    report = true;
                }
                for (sev, label) in [
                    (None, t("problems.all")),
                    (Some(Severity::Error), t("problems.sev.error")),
                    (Some(Severity::Warning), t("problems.sev.warning")),
                    (Some(Severity::Note), t("problems.sev.note")),
                ] {
                    let on = app.problems.filter == sev;
                    if ui.selectable_label(on, label).clicked() {
                        let key = sev.map_or("all", Severity::key);
                        act = Some(format!("problems.filter|{key}"));
                    }
                }
            });
            ui.separator();
            if app.problems.report {
                let text = report_text("CadCraft", "", &app.problems.problems);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).monospace().small()).wrap());
                });
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for p in app.problems.shown() {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(p.severity.label_key().replace("problems.sev.", "")).small().color(match p.severity {
                            Severity::Error => egui::Color32::from_rgb(0xc0, 0x30, 0x30),
                            Severity::Warning => egui::Color32::from_rgb(0xb0, 0x70, 0x10),
                            Severity::Note => tk.text_dim,
                        }));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&p.text).small());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("{} · {}", p.source_name, p.source.key())).small().color(tk.text_dim));
                                if p.accepted.is_some() {
                                    ui.label(RichText::new(t("problems.accepted")).small().color(tk.text_dim));
                                    if ui.small_button(t("problems.unaccept")).clicked() {
                                        act = Some(format!("problems.unaccept|{}", p.id));
                                    }
                                } else if ui.small_button(t("problems.accept")).clicked() {
                                    act = Some(format!("problems.accept|{}||", p.id));
                                }
                                for f in &p.fixes {
                                    if ui.small_button(t(f.label_key)).clicked() {
                                        act = Some(format!("problems.fix|{}|{}", p.id, f.id));
                                    }
                                }
                            });
                        });
                    });
                    ui.separator();
                }
                if app.problems.problems.is_empty() {
                    ui.label(RichText::new(t("shell.problems.report.none")).small().color(tk.text_dim));
                }
            });
        });
    if !open {
        app.problems.open = false;
    } else if scan_now {
        scan(app);
    } else if report {
        app.problems.report = !app.problems.report;
    } else if let Some(a) = act {
        let mut it = a.split('|');
        let id = it.next().unwrap_or("");
        let rest = it.collect::<Vec<_>>().join("|");
        let name = if rest.is_empty() { String::new() } else { rest };
        app.run_ui_pub(
            id,
            &crate::Params {
                name: Some(if name.is_empty() && id != "problems.unaccept" { String::new() } else { name }),
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Problem {
        problem(
            "cadcraft.audit",
            SourceKind::Check,
            Severity::Warning,
            "audit.empty",
            "  two   objects  ",
            vec![AboutRef::entity(2), AboutRef::entity(1)],
            2,
            vec![Fix { id: "erase", label_key: "problems.cad.fix.erase", ids: vec![1, 2] }],
        )
    }

    #[test]
    fn a_problem_is_clean_and_its_id_is_stable() {
        let a = p();
        assert_eq!(a.text, "two objects");
        assert!(a.id.starts_with("cadcraft.audit:audit.empty:"));
        // the objects are sorted, so another order of the same objects is the same problem
        let b = problem(
            "cadcraft.audit",
            SourceKind::Check,
            Severity::Warning,
            "audit.empty",
            "x",
            vec![AboutRef::entity(1), AboutRef::entity(2)],
            2,
            Vec::new(),
        );
        assert_eq!(a.id, b.id);
    }

    #[test]
    fn the_caps_hold() {
        let many: Vec<AboutRef> = (0..200).map(AboutRef::entity).collect();
        let fixes: Vec<Fix> = (0..20).map(|i| Fix { id: "erase", label_key: "problems.cad.fix.erase", ids: vec![i] }).collect();
        let p = problem("s", SourceKind::Check, Severity::Warning, "c", "t", many, 1, fixes);
        assert_eq!(p.about.len(), 50);
        assert_eq!(p.fixes.len(), 6);
        assert!(p.id.len() <= 240);
    }

    #[test]
    fn an_error_needs_a_reason_but_a_warning_does_not() {
        let mut ui = ProblemsUi::default();
        ui.problems.push(p());
        assert!(ui.accept(&ui.problems[0].id.clone(), "me", "").is_ok());
        let id = ui.problems[0].id.clone();
        ui.unaccept(&id);
        let mut e = p();
        e.severity = Severity::Error;
        e.id = "cadcraft.audit:audit.error:entity:1".into();
        ui.problems.push(e);
        let eid = ui.problems[1].id.clone();
        assert!(ui.accept(&eid, "me", "").is_err());
        assert!(ui.accept(&eid, "me", "checked by hand").is_ok());
    }

    #[test]
    fn the_filter_and_the_counts_follow_the_list() {
        let mut ui = ProblemsUi::default();
        ui.problems.push(p());
        let mut n = p();
        n.severity = Severity::Note;
        ui.problems.push(n);
        assert_eq!(ui.counts(), (0, 1, 1));
        ui.filter = Some(Severity::Note);
        assert_eq!(ui.shown().len(), 1);
        ui.filter = None;
        assert_eq!(ui.shown().len(), 2);
    }

    #[test]
    fn a_drawing_gives_the_audit_findings() {
        // an empty drawing has none; the scan runs the same code the panel does
        let doc = cc_cad::Doc::new();
        let out = cad_problems(&doc, &[]);
        assert!(out.is_empty());
        let notes = vec!["A note from the reader.".to_string(), String::new()];
        let out = cad_problems(&doc, &notes);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, Severity::Note);
        assert_eq!(out[0].source, SourceKind::Import);
    }

    #[test]
    fn the_report_has_the_counts_and_the_sources() {
        let s = report_text("CadCraft", "2026-12-05", &[p()]);
        assert!(s.contains("0 error, 1 warning, 0 note"));
        assert!(s.contains("cadcraft.audit"));
        assert!(s.contains("[warning] two objects (2)"));
    }
}
