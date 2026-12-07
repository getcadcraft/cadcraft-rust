//! CadCraft's ribbon and menus (0.5 `input-cadcraft.js`, `ui.inc`'s toolbar, the shell's `app-input-ui.js`): the three
//! input styles as data, and the bar that shows the chosen one over the drafting editor.
//!
//! * [`COMMANDS`]: the command registry of the toolbar, the Layers panel's tools, the status bar's aids, the Model / 3D
//!   tabs and the 3D group (input-cadcraft.js `COMMANDS`, ids never renamed). `cmd` is what the app's own button runs:
//!   its `data-cmd` (typed at the command line, first word run and the rest fed to its prompts, as cadcraft.js's toolbar
//!   does), or `toggle:<name>` / `tab:<n>` / `app:<name>` for the status bar's toggles, the space tabs and the keys-only
//!   commands.
//! * [`STYLES`]: CadCraft (the toolbar of `ui.inc`, [`TOOLBAR`]), Drafting classic and Ribbon (a File menu, quick
//!   buttons, tabs of panels), each with its label overrides. Labels are 0.5's catalog keys (`input.cmd.<id>`,
//!   `input.m.<label>`, `input.style.<id>`, `toolbar.*`, `ui.*`).
//!
//! Everything a button does goes through `UiApp::run` (`input.run {name: id}`), so the CLI and tests reach it.
//! The shell's own words (`shell.input.*`: "it is not in this version", the style legend) come from 0.5's shell
//! catalog ([`crate::lang::SHELL`]); the keys-only Settings and Help open the shell's Settings and help panel.

use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};
use serde_json::{Value, json};

// The command data itself is `cc-ribbon`'s: the desktop window, the ribbon and the SerenityOS window all draw from
// the same tables (the re-export keeps the `crate::ribbon::COMMANDS` / `TOOLBAR` names this crate has always used).
pub use cc_ribbon::*;

use crate::{Params, UiApp, edit::lang_text};

/// The registry and built-in styles as app-input.js takes them (input-cadcraft.js `COMMANDS`, `STYLES` with
/// `DEFAULT_KEYS`, `FAMILY`, `MACROS`).
pub fn registry() -> &'static cc_engine::inputprof::Registry {
    use cc_engine::inputprof as ip;
    static R: std::sync::OnceLock<ip::Registry> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let commands = COMMANDS
            .iter()
            .map(|c| ip::RegCmd {
                id: c.id.into(),
                def_keys: c.keys.iter().map(|k| (*k).to_string()).collect(),
                fixed: c.fixed,
                key_only: c.key_only,
                optional: c.optional,
            })
            .collect();
        let mut keys: ip::JsMap<Vec<String>> = ip::JsMap::new();
        for c in COMMANDS.iter().filter(|c| !c.keys.is_empty() && !c.fixed) {
            keys.set(c.id, c.keys.iter().map(|k| (*k).to_string()).collect());
        }
        let styles = STYLES
            .iter()
            .map(|st| {
                let ribbon = st.layout != "toolbar";
                let m = |l: &str| format!("input.m.{l}");
                let ids = |l: &[&str]| l.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
                ip::Profile {
                    id: st.id.into(),
                    name: format!("input.style.{}", st.id),
                    base: None,
                    builtin: true,
                    added: false,
                    layout: st.layout.into(),
                    command_line: st.command_line.then_some(true),
                    menus: ribbon.then(|| st.menus.iter().map(|(l, items)| ip::Menu { label: m(l), items: ids(items) }).collect()),
                    bar: None,
                    quick: ribbon.then(|| ids(st.quick)),
                    tabs: ribbon.then(|| {
                        st.tabs
                            .iter()
                            .map(|(l, panels)| ip::RTab {
                                label: m(l),
                                panels: panels.iter().map(|(pl, items)| ip::RPanel { label: m(pl), items: ids(items) }).collect(),
                            })
                            .collect()
                    }),
                    labels: st.labels.iter().map(|(a, b)| ((*a).to_string(), (*b).to_string())).collect(),
                    keys: Some(keys.clone()),
                    typed: None,
                    macros: None,
                    mouse: Some(ip::Mouse { wheel: 1, zoom_speed: 1.0, pan2d: ids(st.pan2d), orbit3d: None }),
                }
            })
            .collect();
        ip::Registry {
            commands,
            styles,
            family: vec![("cadcraft".into(), "own".into()), ("drafting".into(), "classic".into()), ("ribbon".into(), "ribbon".into())],
            macros: true,
        }
    })
}

pub fn style(id: &str) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.id == id)
}

/// The label of a command in a style (its override, else `input.cmd.<id>`).
pub fn label(st: &Style, id: &str) -> String {
    let key = st.labels.iter().find(|(c, _)| *c == id).map_or_else(|| format!("input.cmd.{id}"), |(_, k)| (*k).to_string());
    lang_text(&key, &[])
}

/// The toolbar group's label.
pub fn group_label(key: &str) -> String {
    lang_text(&format!("toolbar.group.{}", key.to_ascii_lowercase()), &[])
}

// ---------------------------------------------------------------------------------------------- the bar's state

/// What the window keeps of the bar and the styles (0.5 keeps them in localStorage `cadcraft.input`: app-input.js
/// `writeState`), and the Customize dialog.
#[derive(Clone, Debug)]
pub struct Bar {
    /// the style in use, the person's own styles, the ribbon's open tab …
    pub st: cc_engine::inputprof::State,
    /// Customize… open
    pub draft: Option<crate::inputdlg::Draft>,
    /// web: Import's picker is open
    pub importing: bool,
    /// the key matcher of the style in use (rebuilt when it changes)
    pub matcher: Option<(String, cc_engine::inputprof::KeyMatcher)>,
    /// a sequence's first key was pressed: the second is awaited until then (s)
    pub wait_until: Option<f64>,
    /// the input's clock (s)
    pub clock: f64,
    /// a field or a dialog has the keyboard: the style's keys wait
    pub keys_blocked: bool,
    /// SHORTCUTS' keys were looked at for WL.18's carry
    pub carry_checked: bool,
    /// the open menu: "file", "saveas", "more:<group>", "menu:<group>"
    pub open: Option<String>,
    /// the frame the menu opened in (a click elsewhere closes it, but not the click that opened it)
    opened_at: u64,
    /// the style or tab changed since the host last saved them
    pub dirty: bool,
}

impl Default for Bar {
    fn default() -> Self {
        Bar {
            st: cc_engine::inputprof::State::new(registry()),
            draft: None,
            importing: false,
            matcher: None,
            wait_until: None,
            clock: 0.0,
            keys_blocked: false,
            carry_checked: false,
            open: None,
            opened_at: 0,
            dirty: false,
        }
    }
}

impl Bar {
    /// What the host keeps (app-input.js `writeState`: `{style, custom, tab, …}`).
    pub fn prefs(&self) -> Value {
        cc_engine::inputprof::write_state(&self.st)
    }
    /// Read what the host kept, untrusted (`readState`; the older `{style, tab}` too).
    pub fn load_prefs(&mut self, v: &Value) {
        self.st = cc_engine::inputprof::read_state(v, registry());
        self.matcher = None;
    }
}

// ---------------------------------------------------------------------------------------------- running

/// What a command's button does in this build.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// typed at the command line: the first word runs, the rest answer its prompts
    Engine(&'static str),
    /// one of the window's own commands
    Ui(&'static str, Option<usize>),
    /// the Save as choice of formats
    SaveAs,
    /// the app's button is not in this build
    Missing,
}

/// The action behind a button's `data-cmd` (NEW / OPEN / SAVE are the window's own buttons; the status bar's toggles
/// the window has are its F3 / F8 / F10).
pub fn action(cmd: &'static str) -> Act {
    match cmd {
        "NEW" => Act::Ui("file.new", None),
        "OPEN" => Act::Ui("file.open", None),
        "SAVE" => Act::Ui("file.save", None),
        "SAVEAS" => Act::SaveAs,
        "toggle:osnap" => Act::Ui("edit.osnap", None),
        "toggle:ortho" => Act::Ui("edit.ortho", None),
        "toggle:polar" => Act::Ui("edit.polar", None),
        "toggle:lwt" => Act::Ui("edit.lwt", None),
        "toggle:grid" => Act::Ui("edit.grid", None),
        "tab:1" => Act::Ui("space.select", Some(0)),
        // the shell's Settings and help (settings.rs, help.rs)
        "app:settings" => Act::Ui("settings.open", None),
        "app:help" => Act::Ui("help.toggle", None),
        c if c.starts_with("toggle:") || c.starts_with("tab:") || c.starts_with("app:") => Act::Missing,
        c => Act::Engine(c),
    }
}

/// Click a button whose `data-cmd` is `cmd` (`label` for the status line).
fn press(app: &mut UiApp, cmd: &'static str, label: &str) -> Result<(), String> {
    app.ribbon.open = None;
    match action(cmd) {
        Act::Engine(text) => {
            let ed = app.editor.as_mut().ok_or("input.run: no drawing is open for editing (file.new)")?;
            ed.run_button(text);
            app.sync_editor();
            Ok(())
        }
        Act::Ui(id, index) => app.run(id, &Params { index, ..Default::default() }),
        Act::SaveAs => {
            app.ribbon.open = Some("saveas".into());
            Ok(())
        }
        Act::Missing => {
            // app-input-ui.js: shell.input.cant / shell.input.why.nothere
            let why = crate::lang::shell("shell.input.why.nothere", &[]);
            app.message = crate::lang::shell("shell.input.cant", &[("cmd", label.to_string()), ("why", why)]);
            Ok(())
        }
    }
}

/// [`press`] for the shell (the status bar's toggles): a refusal goes to the status line.
pub fn press_pub(app: &mut UiApp, cmd: &'static str, label: &str) {
    if let Err(e) = press(app, cmd, label) {
        app.error = Some(e);
    }
}

/// The `input.*` commands: `input.style {name}`, `input.tab {index}`, `input.run {name: command id}`,
/// `input.menu {name?}`, `input.saveas {name: format}`.
pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "input.tab" => {
            let i = params.index.or_else(|| params.factor.map(|f| f as usize)).ok_or("input.tab: index is required")?;
            // (one more when My tools fill the Add-ons tab)
            let n = app.input_profile().tabs.map_or(0, |t| t.len()) + usize::from(!app.mytools.data.groups.is_empty());
            if i >= n {
                return Err(format!("input.tab: index {i} is out of range (0..{n})"));
            }
            app.ribbon.st.tab = i;
            app.ribbon.dirty = true;
        }
        "input.run" => {
            let n = params.name.clone().ok_or("input.run: name (a command id) is required")?;
            if let Some(c) = cmd(&n) {
                let p = app.input_profile();
                let l = app.input_label(&p, c.id);
                return press(app, c.cmd, &l);
            }
            // a toolbar button by its data-cmd ("ZOOM E", "CIRCLE T" …)
            let hit = TOOLBAR.iter().find_map(|g| {
                g.tools
                    .iter()
                    .map(|t| t.0)
                    .chain(g.more.iter().map(|i| i.0))
                    .chain(g.menu.iter().flat_map(|m| m.3.iter().map(|i| i.0)))
                    .find(|c| *c == n && *c != "-")
            });
            let c = hit.ok_or_else(|| format!("input.run: no command {n}"))?;
            return press(app, c, c);
        }
        "input.menu" => {
            let n = params.name.clone().filter(|s| !s.is_empty());
            app.ribbon.open = n;
            app.ribbon.opened_at = u64::MAX;
        }
        "input.saveas" => {
            app.ribbon.open = None;
            let f = params.name.clone().ok_or("input.saveas: name (a format) is required")?;
            return app.run("file.save", &Params { name: Some(f), ..Default::default() });
        }
        other => return crate::inputdlg::run(app, other, params),
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------- the dump

fn item_json(st: &Style, id: &str) -> Value {
    if id == "-" {
        return Value::String("-".into());
    }
    json!({"id": id, "label": label(st, id), "cmd": cmd(id).map_or("", |c| c.cmd)})
}

/// The registry and every style, labels in English (`cadcraft-shot ribbon`; forks/tools/ribbondiff.mjs compares it
/// with the frozen 0.5 input-cadcraft.js and ui.inc).
pub fn dump() -> Value {
    let commands: Vec<Value> = COMMANDS
        .iter()
        .map(|c| {
            json!({"id": c.id, "group": c.group, "icon": format!("bi-{}", c.icon), "cmd": c.cmd, "label": lang_text(&format!("input.cmd.{}", c.id), &[]),
                "tab": c.tab, "in3d": c.in3d, "optional": c.optional, "defKeys": c.keys, "fixed": c.fixed, "keyOnly": c.key_only})
        })
        .collect();
    let items = |list: &[Item]| -> Vec<Value> {
        list.iter()
            .map(|(c, l, k)| if *c == "-" { Value::String("-".into()) } else { json!({"cmd": c, "label": lang_text(l, &[]), "key": k}) })
            .collect()
    };
    let toolbar: Vec<Value> = TOOLBAR
        .iter()
        .map(|g| {
            let gl = group_label(g.key);
            json!({
                "group": g.key,
                "label": gl,
                "tools": g.tools.iter().map(|(c, i, l, ti)| json!({"cmd": c, "icon": format!("bi-{i}"), "label": lang_text(l, &[]), "title": lang_text(ti, &[])})).collect::<Vec<_>>(),
                "more": if g.more.is_empty() { Value::Null } else {
                    json!({"label": lang_text("toolbar.more", &[]), "title": lang_text("toolbar.more.title", &[("group", gl.clone())]), "items": items(g.more)})
                },
                "menu": g.menu.map_or(Value::Null, |(l, ti, ll, it)| json!({"label": lang_text(l, &[]), "title": lang_text(ti, &[]), "list": lang_text(ll, &[]), "items": items(it)})),
            })
        })
        .collect();
    let mut styles = serde_json::Map::new();
    for st in STYLES {
        let mut o = serde_json::Map::new();
        o.insert("id".into(), json!(st.id));
        o.insert("name".into(), json!(lang_text(&format!("input.style.{}", st.id), &[])));
        o.insert("layout".into(), json!(st.layout));
        o.insert("commandLine".into(), json!(st.command_line));
        o.insert("pan2d".into(), json!(st.pan2d));
        if st.layout == "toolbar" {
            o.insert("toolbar".into(), Value::Array(toolbar.clone()));
        } else {
            let menus: Vec<Value> = st
                .menus
                .iter()
                .map(|(l, it)| json!({"label": lang_text(&format!("input.m.{l}"), &[]), "items": it.iter().map(|x| item_json(st, x)).collect::<Vec<_>>()}))
                .collect();
            o.insert("menus".into(), Value::Array(menus));
            o.insert("quick".into(), st.quick.iter().map(|x| item_json(st, x)).collect());
            let tabs: Vec<Value> = st
                .tabs
                .iter()
                .map(|(l, ps)| {
                    json!({"label": lang_text(&format!("input.m.{l}"), &[]), "panels": ps.iter().map(|(pl, it)| json!({"label": lang_text(&format!("input.m.{pl}"), &[]), "items": it.iter().map(|x| item_json(st, x)).collect::<Vec<_>>()})).collect::<Vec<_>>()})
                })
                .collect();
            o.insert("tabs".into(), Value::Array(tabs));
        }
        styles.insert(st.id.into(), Value::Object(o));
    }
    json!({"commands": commands, "groups": GROUPS, "styleOrder": STYLE_ORDER, "styles": styles})
}

// ---------------------------------------------------------------------------------------------- icons

/// A pen on a 20 × 20 design grid scaled into `r`.
struct Pen<'a> {
    p: &'a egui::Painter,
    r: Rect,
    c: Color32,
    w: f32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.r.left() + x / 20.0 * self.r.width(), self.r.top() + y / 20.0 * self.r.height())
    }
    fn s(&self, v: f32) -> f32 {
        v / 20.0 * self.r.width()
    }
    fn line(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| self.at(*x, *y)).collect();
        self.p.add(egui::Shape::line(v, Stroke::new(self.w, self.c)));
    }
    fn closed(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| self.at(*x, *y)).collect();
        self.p.add(egui::Shape::closed_line(v, Stroke::new(self.w, self.c)));
    }
    fn fill(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| self.at(*x, *y)).collect();
        self.p.add(egui::Shape::convex_polygon(v, self.c, Stroke::NONE));
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.at(x, y), self.s(r), Stroke::new(self.w, self.c));
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.at(x, y), self.s(r), self.c);
    }
    fn arc(&self, x: f32, y: f32, r: f32, a0: f32, a1: f32) {
        let n = 16;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                (x + r * a.cos(), y - r * a.sin())
            })
            .collect();
        self.line(&pts);
    }
    fn arrow(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.line(&[(x0, y0), (x1, y1)]);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (ux, uy) = (dx / l * 4.0, dy / l * 4.0);
        self.line(&[(x1 - ux - uy * 0.7, y1 - uy + ux * 0.7), (x1, y1), (x1 - ux + uy * 0.7, y1 - uy - ux * 0.7)]);
    }
}

/// Draw one of the bar's icons (thin monochrome line icons on the 20 px grid; a shape for each of 0.5's names, by
/// family where several share one look).
pub fn paint_icon(painter: &egui::Painter, r: Rect, name: &str, color: Color32) {
    let p = Pen { p: painter, r, c: color, w: (r.width() / 14.0).clamp(1.0, 2.0) };
    match name {
        "slash-lg" => p.line(&[(4.0, 16.0), (16.0, 4.0)]),
        "vector-pen" => {
            p.line(&[(3.0, 16.0), (8.0, 6.0), (13.0, 13.0), (17.0, 4.0)]);
            p.dot(8.0, 6.0, 1.2);
            p.dot(13.0, 13.0, 1.2);
        }
        "circle" => p.circle(10.0, 10.0, 6.5),
        "circle-fill" => p.dot(10.0, 10.0, 6.5),
        "circle-half" => {
            p.circle(10.0, 10.0, 6.5);
            p.fill(&[(10.0, 3.5), (13.3, 4.4), (15.6, 6.7), (16.5, 10.0), (15.6, 13.3), (13.3, 15.6), (10.0, 16.5)]);
        }
        "record-circle" => {
            p.circle(10.0, 10.0, 7.0);
            p.dot(10.0, 10.0, 2.5);
        }
        "record" => p.dot(10.0, 10.0, 3.5),
        "bullseye" => {
            p.circle(10.0, 10.0, 7.0);
            p.circle(10.0, 10.0, 4.0);
            p.dot(10.0, 10.0, 1.2);
        }
        "slash-circle" => {
            p.circle(10.0, 10.0, 7.0);
            p.line(&[(5.0, 15.0), (15.0, 5.0)]);
        }
        "bezier2" | "bezier" => {
            p.arc(10.0, 15.0, 7.0, 0.0, 180.0);
            p.dot(3.0, 15.0, 1.2);
            p.dot(17.0, 15.0, 1.2);
        }
        "square" => p.rect(4.0, 4.0, 16.0, 16.0),
        "list-check" => {
            p.line(&[(3.0, 6.0), (4.5, 7.5), (7.0, 4.5)]);
            p.line(&[(3.0, 12.0), (4.5, 13.5), (7.0, 10.5)]);
            p.line(&[(9.0, 6.0), (17.0, 6.0)]);
            p.line(&[(9.0, 12.0), (17.0, 12.0)]);
            p.line(&[(9.0, 16.0), (17.0, 16.0)]);
        }
        "c-circle" => {
            p.circle(10.0, 10.0, 7.0);
            p.arc(10.0, 10.0, 3.5, 40.0, 320.0);
        }
        "square-half" => {
            p.rect(4.0, 4.0, 16.0, 16.0);
            p.fill(&[(10.0, 4.0), (16.0, 4.0), (16.0, 16.0), (10.0, 16.0)]);
        }
        "reception-4" => {
            p.rect(3.0, 13.0, 6.0, 17.0);
            p.rect(7.5, 10.0, 10.5, 17.0);
            p.rect(12.0, 7.0, 15.0, 17.0);
            p.rect(16.5, 3.0, 19.0, 17.0);
        }
        "image-alt" => {
            p.line(&[(2.0, 16.0), (7.0, 8.0), (11.0, 13.0), (14.0, 10.0), (18.0, 16.0)]);
            p.circle(14.0, 5.0, 1.8);
        }
        "signpost-split" => {
            p.line(&[(10.0, 3.0), (10.0, 18.0)]);
            p.closed(&[(4.0, 5.0), (14.0, 5.0), (16.0, 7.0), (14.0, 9.0), (4.0, 9.0)]);
            p.closed(&[(16.0, 11.0), (6.0, 11.0), (4.0, 13.0), (6.0, 15.0), (16.0, 15.0)]);
        }
        "slash-square" => {
            p.rect(3.0, 3.0, 17.0, 17.0);
            p.line(&[(6.0, 14.0), (14.0, 6.0)]);
        }
        "plug" => {
            p.line(&[(7.0, 2.0), (7.0, 6.0)]);
            p.line(&[(13.0, 2.0), (13.0, 6.0)]);
            p.closed(&[(4.0, 6.0), (16.0, 6.0), (16.0, 10.0), (12.0, 14.0), (8.0, 14.0), (4.0, 10.0)]);
            p.line(&[(10.0, 14.0), (10.0, 18.0)]);
        }
        "calculator" => {
            p.rect(4.0, 2.0, 16.0, 18.0);
            p.rect(6.5, 4.5, 13.5, 7.5);
            for y in [10.5, 13.0, 15.5] {
                for x in [7.5, 10.0, 12.5] {
                    p.dot(x, y, 0.8);
                }
            }
        }
        "hexagon" => p.closed(&[(10.0, 3.0), (16.0, 6.5), (16.0, 13.5), (10.0, 17.0), (4.0, 13.5), (4.0, 6.5)]),
        "egg" => {
            p.arc(10.0, 10.0, 7.0, 0.0, 360.0);
            p.line(&[(3.0, 10.0), (17.0, 10.0)]);
        }
        "type" => {
            p.line(&[(4.0, 5.0), (16.0, 5.0)]);
            p.line(&[(10.0, 5.0), (10.0, 16.0)]);
        }
        "text-paragraph" => {
            for y in [5.0, 9.0, 13.0] {
                p.line(&[(3.0, y), (17.0, y)]);
            }
            p.line(&[(3.0, 17.0), (11.0, 17.0)]);
        }
        "grid-3x3" | "grid-3x3-gap" | "grid" | "grid-3x2" => {
            p.rect(3.0, 3.0, 17.0, 17.0);
            p.line(&[(7.7, 3.0), (7.7, 17.0)]);
            p.line(&[(12.3, 3.0), (12.3, 17.0)]);
            if name != "grid-3x2" {
                p.line(&[(3.0, 7.7), (17.0, 7.7)]);
            }
            p.line(&[(3.0, 12.3), (17.0, 12.3)]);
        }
        "dot" => p.dot(10.0, 10.0, 2.5),
        "arrows" | "arrow-left-right" => {
            p.arrow(10.0, 10.0, 17.0, 10.0);
            p.arrow(10.0, 10.0, 3.0, 10.0);
        }
        "arrows-vertical" | "arrows-expand-vertical" => {
            p.arrow(10.0, 10.0, 10.0, 3.0);
            p.arrow(10.0, 10.0, 10.0, 17.0);
            if name == "arrows-expand-vertical" {
                p.line(&[(3.0, 10.0), (17.0, 10.0)]);
            }
        }
        "arrow-up-right" | "box-arrow-up-right" => {
            p.arrow(4.0, 16.0, 16.0, 4.0);
            if name == "box-arrow-up-right" {
                p.line(&[(10.0, 4.0), (4.0, 4.0), (4.0, 16.0), (16.0, 16.0), (16.0, 10.0)]);
            }
        }
        "arrow-up-left" => {
            p.arrow(16.0, 16.0, 4.0, 4.0);
            p.line(&[(16.0, 16.0), (18.0, 16.0)]);
        }
        "arrows-move" => {
            p.arrow(10.0, 10.0, 10.0, 2.5);
            p.arrow(10.0, 10.0, 10.0, 17.5);
            p.arrow(10.0, 10.0, 2.5, 10.0);
            p.arrow(10.0, 10.0, 17.5, 10.0);
        }
        "arrows-angle-expand" | "arrows-fullscreen" => {
            p.arrow(10.0, 10.0, 3.5, 16.5);
            p.arrow(10.0, 10.0, 16.5, 3.5);
            if name == "arrows-fullscreen" {
                p.arrow(10.0, 10.0, 3.5, 3.5);
                p.arrow(10.0, 10.0, 16.5, 16.5);
            }
        }
        "arrows-angle-contract" => {
            p.arrow(3.5, 16.5, 9.0, 11.0);
            p.arrow(16.5, 3.5, 11.0, 9.0);
        }
        "copy" | "files" => {
            p.rect(7.0, 3.0, 17.0, 13.0);
            p.line(&[(13.0, 17.0), (3.0, 17.0), (3.0, 7.0)]);
        }
        "arrow-repeat" => {
            p.arc(10.0, 10.0, 6.0, 30.0, 300.0);
            p.arrow(13.0, 13.5, 15.2, 13.0);
        }
        "arrow-counterclockwise" => {
            p.arc(10.0, 10.0, 6.0, -60.0, 200.0);
            p.arrow(4.4, 12.0, 4.0, 13.5);
        }
        "arrow-clockwise" => {
            p.arc(10.0, 10.0, 6.0, -20.0, 240.0);
            p.arrow(15.6, 12.0, 16.0, 13.5);
        }
        "symmetry-vertical" => {
            p.line(&[(10.0, 2.0), (10.0, 18.0)]);
            p.closed(&[(8.0, 5.0), (8.0, 15.0), (3.0, 15.0)]);
            p.closed(&[(12.0, 5.0), (12.0, 15.0), (17.0, 15.0)]);
        }
        "distribute-vertical" | "distribute-horizontal" => {
            if name == "distribute-vertical" {
                p.line(&[(3.0, 4.0), (17.0, 4.0)]);
                p.rect(5.0, 8.0, 15.0, 12.0);
                p.line(&[(3.0, 16.0), (17.0, 16.0)]);
            } else {
                p.line(&[(4.0, 3.0), (4.0, 17.0)]);
                p.rect(8.0, 5.0, 12.0, 15.0);
                p.line(&[(16.0, 3.0), (16.0, 17.0)]);
            }
        }
        "scissors" => {
            p.circle(6.0, 15.0, 2.5);
            p.circle(14.0, 15.0, 2.5);
            p.line(&[(7.5, 13.0), (15.0, 3.0)]);
            p.line(&[(12.5, 13.0), (5.0, 3.0)]);
        }
        "triangle-half" | "triangle" => {
            p.closed(&[(10.0, 3.0), (17.0, 16.0), (3.0, 16.0)]);
            if name == "triangle-half" {
                p.fill(&[(10.0, 3.0), (10.0, 16.0), (3.0, 16.0)]);
            }
        }
        "asterisk" => {
            p.line(&[(10.0, 3.0), (10.0, 17.0)]);
            p.line(&[(4.0, 6.5), (16.0, 13.5)]);
            p.line(&[(4.0, 13.5), (16.0, 6.5)]);
        }
        "eraser" => {
            p.closed(&[(3.0, 13.0), (11.0, 5.0), (17.0, 11.0), (11.0, 17.0), (7.0, 17.0)]);
            p.line(&[(7.0, 9.0), (13.0, 15.0)]);
        }
        "link" | "link-45deg" | "paperclip" => {
            p.arc(7.0, 13.0, 3.5, 45.0, 315.0);
            p.arc(13.0, 7.0, 3.5, 225.0, 495.0);
            p.line(&[(8.0, 12.0), (12.0, 8.0)]);
        }
        "brush" => {
            p.line(&[(16.0, 3.0), (9.0, 11.0)]);
            p.closed(&[(9.0, 11.0), (6.0, 11.0), (3.0, 17.0), (9.0, 14.0)]);
        }
        "cloud" | "cloud-plus" | "cloud-haze2" => {
            p.arc(7.0, 12.0, 3.5, 90.0, 270.0);
            p.arc(10.0, 9.0, 4.0, 10.0, 170.0);
            p.arc(14.0, 12.0, 3.0, -90.0, 90.0);
            p.line(&[(7.0, 15.5), (14.0, 15.0)]);
            if name == "cloud-plus" {
                p.line(&[(10.0, 10.0), (10.0, 14.0)]);
                p.line(&[(8.0, 12.0), (12.0, 12.0)]);
            }
        }
        "magic" => {
            p.line(&[(3.0, 17.0), (13.0, 7.0)]);
            p.line(&[(15.0, 2.0), (15.0, 6.0)]);
            p.line(&[(13.0, 4.0), (17.0, 4.0)]);
        }
        "bookmark" => p.line(&[(6.0, 3.0), (14.0, 3.0), (14.0, 17.0), (10.0, 13.5), (6.0, 17.0), (6.0, 3.0)]),
        "bounding-box" | "bounding-box-circles" => {
            p.rect(5.0, 5.0, 15.0, 15.0);
            for (x, y) in [(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)] {
                if name == "bounding-box" {
                    p.rect(x - 1.5, y - 1.5, x + 1.5, y + 1.5);
                } else {
                    p.circle(x, y, 1.8);
                }
            }
        }
        "sliders" => {
            for (y, x) in [(5.0, 13.0), (10.0, 7.0), (15.0, 11.0)] {
                p.line(&[(3.0, y), (17.0, y)]);
                p.dot(x, y, 1.8);
            }
        }
        "dash-lg" => p.line(&[(3.0, 10.0), (17.0, 10.0)]),
        "grip-vertical" => p.line(&[(10.0, 3.0), (10.0, 17.0)]),
        "pause" => {
            p.line(&[(7.0, 4.0), (7.0, 16.0)]);
            p.line(&[(13.0, 4.0), (13.0, 16.0)]);
        }
        "plus-lg" => {
            p.line(&[(10.0, 3.0), (10.0, 17.0)]);
            p.line(&[(3.0, 10.0), (17.0, 10.0)]);
        }
        "lock" => {
            p.rect(5.0, 9.0, 15.0, 17.0);
            p.arc(10.0, 9.0, 3.5, 0.0, 180.0);
        }
        "three-dots" => {
            for x in [5.0, 10.0, 15.0] {
                p.dot(x, 10.0, 1.4);
            }
        }
        "x-octagon" | "x-square" => {
            if name == "x-square" {
                p.rect(3.0, 3.0, 17.0, 17.0);
            } else {
                p.closed(&[(7.0, 3.0), (13.0, 3.0), (17.0, 7.0), (17.0, 13.0), (13.0, 17.0), (7.0, 17.0), (3.0, 13.0), (3.0, 7.0)]);
            }
            p.line(&[(7.0, 7.0), (13.0, 13.0)]);
            p.line(&[(13.0, 7.0), (7.0, 13.0)]);
        }
        "eye" | "eye-slash" => {
            p.arc(10.0, 14.0, 8.0, 30.0, 150.0);
            p.arc(10.0, 6.0, 8.0, 210.0, 330.0);
            p.circle(10.0, 10.0, 2.2);
            if name == "eye-slash" {
                p.line(&[(3.0, 17.0), (17.0, 3.0)]);
            }
        }
        "box" | "badge-3d" | "box-arrow-up" | "box-arrow-in-down" => {
            p.closed(&[(10.0, 3.0), (17.0, 6.5), (17.0, 14.0), (10.0, 17.5), (3.0, 14.0), (3.0, 6.5)]);
            p.line(&[(3.0, 6.5), (10.0, 10.0), (17.0, 6.5)]);
            p.line(&[(10.0, 10.0), (10.0, 17.5)]);
        }
        "database" => {
            p.arc(10.0, 5.0, 6.0, 0.0, 360.0);
            p.line(&[(4.0, 5.0), (4.0, 15.0)]);
            p.line(&[(16.0, 5.0), (16.0, 15.0)]);
            p.arc(10.0, 15.0, 6.0, 180.0, 360.0);
        }
        "collection" => {
            p.rect(3.0, 8.0, 17.0, 17.0);
            p.line(&[(5.0, 5.5), (15.0, 5.5)]);
            p.line(&[(7.0, 3.0), (13.0, 3.0)]);
        }
        "pencil-square" | "input-cursor-text" | "input-cursor" => {
            p.rect(3.0, 5.0, 15.0, 17.0);
            p.line(&[(9.0, 11.0), (17.0, 3.0)]);
        }
        "tag" => {
            p.closed(&[(3.0, 3.0), (10.0, 3.0), (17.0, 10.0), (10.0, 17.0), (3.0, 10.0)]);
            p.dot(7.0, 7.0, 1.2);
        }
        "123" => {
            p.line(&[(3.0, 7.0), (5.0, 5.0), (5.0, 15.0)]);
            p.line(&[(8.0, 7.0), (10.0, 5.0), (12.0, 7.0), (8.0, 15.0), (12.0, 15.0)]);
            p.line(&[(14.0, 5.0), (17.0, 5.0), (15.0, 9.0), (17.0, 12.0), (14.0, 15.0)]);
        }
        "trash" => {
            p.line(&[(3.0, 5.0), (17.0, 5.0)]);
            p.line(&[(8.0, 5.0), (8.0, 3.0), (12.0, 3.0), (12.0, 5.0)]);
            p.closed(&[(5.0, 5.0), (15.0, 5.0), (14.0, 17.0), (6.0, 17.0)]);
        }
        "layers" | "layers-fill" => {
            p.closed(&[(10.0, 3.0), (17.0, 7.0), (10.0, 11.0), (3.0, 7.0)]);
            p.line(&[(3.0, 11.0), (10.0, 15.0), (17.0, 11.0)]);
            if name == "layers-fill" {
                p.fill(&[(10.0, 3.0), (17.0, 7.0), (10.0, 11.0), (3.0, 7.0)]);
            }
        }
        "snow" => {
            p.line(&[(10.0, 2.5), (10.0, 17.5)]);
            p.line(&[(3.5, 6.0), (16.5, 14.0)]);
            p.line(&[(3.5, 14.0), (16.5, 6.0)]);
        }
        "sun" => {
            p.circle(10.0, 10.0, 3.5);
            for a in (0..8).map(|i| i as f32 * 45.0_f32.to_radians()) {
                p.line(&[(10.0 + 5.5 * a.cos(), 10.0 + 5.5 * a.sin()), (10.0 + 7.5 * a.cos(), 10.0 + 7.5 * a.sin())]);
            }
        }
        "check2-circle" | "check2-all" => {
            if name == "check2-circle" {
                p.circle(10.0, 10.0, 7.0);
            }
            p.line(&[(6.0, 10.0), (9.0, 13.0), (14.5, 7.0)]);
        }
        "intersect" | "union" | "subtract" => {
            p.rect(3.0, 3.0, 13.0, 13.0);
            p.rect(7.0, 7.0, 17.0, 17.0);
            match name {
                "intersect" => p.fill(&[(7.0, 7.0), (13.0, 7.0), (13.0, 13.0), (7.0, 13.0)]),
                "subtract" => p.fill(&[(3.0, 3.0), (13.0, 3.0), (13.0, 7.0), (7.0, 7.0), (7.0, 13.0), (3.0, 13.0)]),
                _ => {}
            }
        }
        "layout-text-window" | "window" | "layout-split" | "layout-sidebar" | "layout-sidebar-inset" | "layout-sidebar-inset-reverse" => {
            p.rect(3.0, 4.0, 17.0, 16.0);
            match name {
                "window" | "layout-text-window" => p.line(&[(3.0, 7.0), (17.0, 7.0)]),
                "layout-split" => p.line(&[(10.0, 4.0), (10.0, 16.0)]),
                "layout-sidebar" | "layout-sidebar-inset" => p.line(&[(7.0, 4.0), (7.0, 16.0)]),
                _ => p.line(&[(13.0, 4.0), (13.0, 16.0)]),
            }
        }
        "clipboard" | "clipboard-plus" | "clipboard-check" => {
            p.rect(4.0, 4.0, 16.0, 18.0);
            p.rect(7.0, 2.5, 13.0, 5.5);
            if name == "clipboard-plus" {
                p.line(&[(10.0, 9.0), (10.0, 15.0)]);
                p.line(&[(7.0, 12.0), (13.0, 12.0)]);
            } else if name == "clipboard-check" {
                p.line(&[(7.0, 12.0), (9.0, 14.0), (13.0, 10.0)]);
            }
        }
        "funnel" => p.closed(&[(3.0, 4.0), (17.0, 4.0), (11.5, 10.5), (11.5, 16.0), (8.5, 17.0), (8.5, 10.5)]),
        "ui-checks" => {
            p.rect(3.0, 4.0, 7.0, 8.0);
            p.rect(3.0, 12.0, 7.0, 16.0);
            p.line(&[(10.0, 6.0), (17.0, 6.0)]);
            p.line(&[(10.0, 14.0), (17.0, 14.0)]);
        }
        "search" | "zoom-in" => {
            p.circle(8.5, 8.5, 5.0);
            p.line(&[(12.0, 12.0), (17.0, 17.0)]);
            if name == "zoom-in" {
                p.line(&[(8.5, 6.0), (8.5, 11.0)]);
                p.line(&[(6.0, 8.5), (11.0, 8.5)]);
            }
        }
        "skip-backward" => {
            p.closed(&[(10.0, 5.0), (10.0, 15.0), (4.0, 10.0)]);
            p.closed(&[(16.0, 5.0), (16.0, 15.0), (10.0, 10.0)]);
        }
        "compass" => {
            p.circle(10.0, 10.0, 7.0);
            p.closed(&[(13.0, 7.0), (11.0, 11.0), (7.0, 13.0), (9.0, 9.0)]);
        }
        "globe" => {
            p.circle(10.0, 10.0, 7.0);
            p.line(&[(3.0, 10.0), (17.0, 10.0)]);
            p.arc(10.0, 10.0, 7.0, 90.0, 90.0);
            p.closed(&[(10.0, 3.0), (12.5, 10.0), (10.0, 17.0), (7.5, 10.0)]);
        }
        "map" => {
            p.line(&[(3.0, 5.0), (8.0, 3.0), (12.0, 5.0), (17.0, 3.0), (17.0, 15.0), (12.0, 17.0), (8.0, 15.0), (3.0, 17.0), (3.0, 5.0)])
        }
        "rulers" => {
            p.closed(&[(3.0, 3.0), (6.0, 3.0), (6.0, 14.0), (17.0, 14.0), (17.0, 17.0), (3.0, 17.0)]);
            for y in [6.0, 9.0, 12.0] {
                p.line(&[(3.0, y), (4.5, y)]);
            }
        }
        "magnet" => {
            p.arc(10.0, 9.0, 6.0, 180.0, 360.0);
            p.line(&[(4.0, 9.0), (4.0, 3.0)]);
            p.line(&[(16.0, 9.0), (16.0, 3.0)]);
            p.line(&[(4.0, 6.0), (7.0, 6.0)]);
            p.line(&[(13.0, 6.0), (16.0, 6.0)]);
        }
        "border-width" => {
            p.line(&[(3.0, 5.0), (17.0, 5.0)]);
            p.dot(10.0, 10.0, 0.0);
            p.p.rect_filled(Rect::from_min_max(p.at(3.0, 9.0), p.at(17.0, 11.5)), 0.0, color);
            p.p.rect_filled(Rect::from_min_max(p.at(3.0, 14.0), p.at(17.0, 17.5)), 0.0, color);
        }
        "camera" | "camera-video" => {
            p.rect(3.0, 6.0, 14.0, 15.0);
            p.closed(&[(14.0, 9.0), (17.0, 7.0), (17.0, 14.0), (14.0, 12.0)]);
        }
        "transparency" => {
            p.circle(10.0, 10.0, 7.0);
            p.line(&[(3.0, 10.0), (17.0, 10.0)]);
            p.line(&[(5.0, 6.0), (15.0, 6.0)]);
            p.line(&[(5.0, 14.0), (15.0, 14.0)]);
        }
        "printer" => {
            p.rect(3.0, 8.0, 17.0, 14.0);
            p.rect(6.0, 3.0, 14.0, 8.0);
            p.rect(6.0, 12.0, 14.0, 17.0);
        }
        "download" | "file-earmark-arrow-down" => {
            p.arrow(10.0, 3.0, 10.0, 13.0);
            p.line(&[(3.0, 12.0), (3.0, 17.0), (17.0, 17.0), (17.0, 12.0)]);
        }
        "folder2-open" => {
            p.line(&[(3.0, 16.0), (3.0, 4.0), (8.0, 4.0), (10.0, 6.0), (16.0, 6.0), (16.0, 9.0)]);
            p.closed(&[(3.0, 16.0), (6.0, 9.0), (18.0, 9.0), (15.0, 16.0)]);
        }
        "gear" => {
            // eight teeth round a ring (0.7's gear)
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let (c, s) = (a.cos(), a.sin());
                p.line(&[(10.0 + 5.2 * c, 10.0 + 5.2 * s), (10.0 + 7.6 * c, 10.0 + 7.6 * s)]);
            }
            p.circle(10.0, 10.0, 5.2);
            p.circle(10.0, 10.0, 2.2);
        }
        "x-lg" => {
            p.line(&[(4.0, 4.0), (16.0, 16.0)]);
            p.line(&[(16.0, 4.0), (4.0, 16.0)]);
        }
        "pin-angle" => {
            p.closed(&[(11.0, 3.0), (17.0, 9.0), (15.0, 10.0), (11.5, 13.5), (11.5, 16.0), (4.0, 8.5), (6.5, 8.5), (10.0, 5.0)]);
            p.line(&[(7.5, 12.5), (3.0, 17.0)]);
        }
        "clock-history" => {
            p.arc(10.0, 10.0, 7.0, -60.0, 250.0);
            p.line(&[(10.0, 5.5), (10.0, 10.0), (13.5, 12.0)]);
        }
        "cloud-arrow-down" => {
            p.arc(7.0, 11.0, 3.5, 90.0, 270.0);
            p.arc(11.0, 9.0, 5.0, 10.0, 160.0);
            p.arc(15.0, 12.5, 2.5, -90.0, 80.0);
            p.line(&[(7.0, 15.0), (15.0, 15.0)]);
            p.line(&[(10.5, 9.0), (10.5, 13.0)]);
            p.line(&[(8.8, 11.4), (10.5, 13.0), (12.2, 11.4)]);
        }
        "fullscreen" => {
            for (x, y, dx, dy) in [(3.0, 3.0, 1.0, 1.0), (17.0, 3.0, -1.0, 1.0), (3.0, 17.0, 1.0, -1.0), (17.0, 17.0, -1.0, -1.0)] {
                p.line(&[(x, y + 4.0 * dy), (x, y), (x + 4.0 * dx, y)]);
            }
        }
        "house" => {
            p.line(&[(2.5, 10.0), (10.0, 3.0), (17.5, 10.0)]);
            p.line(&[(5.0, 8.0), (5.0, 17.0), (15.0, 17.0), (15.0, 8.0)]);
        }
        "plus" => {
            p.line(&[(10.0, 4.0), (10.0, 16.0)]);
            p.line(&[(4.0, 10.0), (16.0, 10.0)]);
        }
        "play-fill" => p.fill(&[(5.0, 3.5), (16.0, 10.0), (5.0, 16.5)]),
        "bar-chart-steps" => {
            for (i, y) in [4.0_f32, 8.0, 12.0, 16.0].iter().enumerate() {
                let x = 3.0 + i as f32 * 3.5;
                p.line(&[(x, *y), (x + 6.0, *y)]);
            }
            p.line(&[(3.0, 2.5), (3.0, 17.5), (17.5, 17.5)]);
        }
        "unlock" => {
            p.rect(4.0, 9.0, 16.0, 17.0);
            p.arc(13.0, 6.5, 3.5, 0.0, 180.0);
            p.line(&[(16.5, 6.5), (16.5, 8.0)]);
        }
        "chevron-up" => p.line(&[(4.0, 13.0), (10.0, 7.0), (16.0, 13.0)]),
        "cursor" => p.closed(&[(4.0, 3.0), (16.0, 9.0), (10.5, 10.5), (8.5, 16.5)]),
        "hand-index-thumb" => {
            p.line(&[(8.0, 11.0), (8.0, 3.5), (10.0, 3.5), (10.0, 9.0)]);
            p.line(&[(10.0, 8.0), (12.5, 8.0), (12.5, 9.5)]);
            p.line(&[(12.5, 9.0), (15.0, 9.0), (15.0, 13.0), (13.0, 17.0), (8.0, 17.0), (4.5, 12.0), (5.5, 11.0), (8.0, 12.5)]);
        }
        "pencil" | "highlighter" => {
            p.closed(&[(13.5, 3.0), (17.0, 6.5), (7.0, 16.5), (3.0, 17.0), (3.5, 13.0)]);
            p.line(&[(11.5, 5.0), (15.0, 8.5)]);
            if name == "highlighter" {
                p.line(&[(2.0, 18.5), (9.0, 18.5)]);
            }
        }
        "activity" => p.line(&[(2.0, 10.0), (6.0, 10.0), (8.0, 4.0), (12.0, 16.0), (14.0, 10.0), (18.0, 10.0)]),
        "pentagon" => p.closed(&[(10.0, 3.0), (17.0, 8.0), (14.5, 16.5), (5.5, 16.5), (3.0, 8.0)]),
        "chat-left-text" => {
            p.closed(&[(3.0, 4.0), (17.0, 4.0), (17.0, 14.0), (7.0, 14.0), (3.0, 17.5)]);
            p.line(&[(6.0, 7.5), (14.0, 7.5)]);
            p.line(&[(6.0, 10.5), (11.0, 10.5)]);
        }
        "sticky" => {
            p.closed(&[(3.0, 3.0), (17.0, 3.0), (17.0, 12.0), (12.0, 17.0), (3.0, 17.0)]);
            p.line(&[(12.0, 17.0), (12.0, 12.0), (17.0, 12.0)]);
        }
        "patch-check" => {
            p.circle(10.0, 10.0, 7.0);
            p.line(&[(6.5, 10.0), (9.0, 12.5), (13.5, 7.5)]);
        }
        "hash" => {
            p.line(&[(8.0, 3.0), (6.5, 17.0)]);
            p.line(&[(13.5, 3.0), (12.0, 17.0)]);
            p.line(&[(4.0, 7.5), (16.5, 7.5)]);
            p.line(&[(3.5, 12.5), (16.0, 12.5)]);
        }
        "arrow-90deg-up" => {
            p.line(&[(16.0, 16.0), (8.0, 16.0), (8.0, 4.0)]);
            p.line(&[(4.5, 7.5), (8.0, 4.0), (11.5, 7.5)]);
        }
        // (a picture drawn over the button instead)
        "" => {}
        "star" => p.closed(&[
            (10.0, 2.5),
            (12.2, 7.4),
            (17.5, 7.9),
            (13.5, 11.4),
            (14.7, 16.6),
            (10.0, 13.9),
            (5.3, 16.6),
            (6.5, 11.4),
            (2.5, 7.9),
            (7.8, 7.4),
        ]),
        "grid-dots" => {
            for y in [4.0, 10.0, 16.0] {
                for x in [4.0, 10.0, 16.0] {
                    p.dot(x, y, 1.0);
                }
            }
        }
        "question-circle" => {
            p.circle(10.0, 10.0, 7.0);
            p.arc(10.0, 8.0, 2.5, -90.0, 180.0);
            p.dot(10.0, 14.0, 0.8);
        }
        "keyboard" | "card-text" | "filetype-js" | "file-earmark-code" | "file-earmark-plus" => {
            if name == "keyboard" {
                p.rect(2.0, 6.0, 18.0, 15.0);
                p.line(&[(6.0, 12.0), (14.0, 12.0)]);
                for x in [5.0, 8.0, 11.0, 14.0] {
                    p.dot(x, 9.0, 0.8);
                }
            } else {
                p.closed(&[(4.0, 2.5), (12.0, 2.5), (16.0, 6.5), (16.0, 17.5), (4.0, 17.5)]);
                match name {
                    "file-earmark-plus" => {
                        p.line(&[(10.0, 8.0), (10.0, 14.0)]);
                        p.line(&[(7.0, 11.0), (13.0, 11.0)]);
                    }
                    "file-earmark-code" | "filetype-js" => {
                        p.line(&[(8.5, 9.0), (6.5, 11.5), (8.5, 14.0)]);
                        p.line(&[(11.5, 9.0), (13.5, 11.5), (11.5, 14.0)]);
                    }
                    _ => {
                        for y in [8.0, 11.0, 14.0] {
                            p.line(&[(7.0, y), (13.0, y)]);
                        }
                    }
                }
            }
        }
        _ => p.rect(5.0, 5.0, 15.0, 15.0),
    }
}

// ---------------------------------------------------------------------------------------------- the bar

/// One button: icon then label (toolbar) or icon over label (ribbon, `big`), or the icon alone (`icon_only`).
fn tool_button(
    ui: &mut egui::Ui,
    tk: &crate::theme::Tokens,
    icon: &str,
    label: &str,
    big: bool,
    icon_only: bool,
    pressed: bool,
) -> egui::Response {
    let font = egui::FontId::proportional(11.0);
    // a ribbon button's label wraps onto two lines (a long "Circle: tangent, tangent, radius")
    let galley = if big {
        ui.painter().layout(label.to_string(), font.clone(), tk.text, 84.0)
    } else {
        ui.painter().layout_no_wrap(label.to_string(), font.clone(), tk.text)
    };
    let size = if icon_only {
        Vec2::new(22.0, 22.0)
    } else if big {
        Vec2::new((galley.size().x + 8.0).max(40.0), (30.0 + galley.size().y).max(54.0))
    } else {
        Vec2::new(galley.size().x + 26.0, 22.0)
    };
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let bg = if pressed {
        tk.row_selected
    } else if resp.hovered() {
        tk.panel_darker
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, f32::from(tk.radius), bg);
    let ink = if resp.hovered() || pressed { tk.text_strong } else { tk.text };
    if icon_only {
        paint_icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(16.0)), icon, ink);
    } else if big {
        paint_icon(ui.painter(), Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 14.0), Vec2::splat(20.0)), icon, ink);
        ui.painter().galley(Pos2::new(rect.center().x - galley.size().x / 2.0, rect.top() + 27.0), galley, ink);
    } else {
        paint_icon(ui.painter(), Rect::from_min_size(Pos2::new(rect.left() + 4.0, rect.center().y - 8.0), Vec2::splat(16.0)), icon, ink);
        ui.painter().galley(Pos2::new(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, ink);
    }
    resp
}

use crate::shell::{TB_GAP, TB_GROUP_H, TB_PAD_X, tool_width as tool_w};

/// A My tools group as the bar receives it: its name, then each button's (id, label, tip, PNG texture).
type MyGroup = (String, Vec<(String, String, String, Option<egui::TextureId>)>);

/// Where each toolbar group goes: its top-left (relative to the bar), its width, its buttons' widths.
pub struct TbGroup {
    pub pos: Pos2,
    pub width: f32,
    pub tools: Vec<f32>,
    pub more: Option<f32>,
}

/// The toolbar laid out in `width`: groups left to right, wrapping to a new row when the next does not fit.
pub struct TbLayout {
    pub groups: Vec<TbGroup>,
    /// My tools' groups after the app's own (their buttons' widths)
    pub my: Vec<TbGroup>,
    pub picker: Pos2,
    pub height: f32,
    /// the Toolbar rows setting made the dock wider than the bar: it scrolls sideways
    pub scroll: bool,
    /// how wide the groups (and the picker) are when `scroll` is set
    pub content_w: f32,
    pub rows: usize,
}

pub fn toolbar_layout(ui: &egui::Ui, width: f32, my_labels: &[Vec<String>], setting: crate::layout::Rows) -> TbLayout {
    let mut widths: Vec<f32> = Vec::new();
    let mut tools7: Vec<Vec<f32>> = Vec::new();
    let mut mores: Vec<Option<f32>> = Vec::new();
    for g in TOOLBAR {
        let tools: Vec<f32> = g.tools.iter().map(|(_, _, lk, _)| tool_w(ui, &lang_text(lk, &[]))).collect();
        let more = if !g.more.is_empty() {
            Some(tool_w(ui, &lang_text("toolbar.more", &[])))
        } else {
            g.menu.map(|(ml, ..)| tool_w(ui, &lang_text(ml, &[])))
        };
        let n = tools.len() + usize::from(more.is_some());
        let inner: f32 = tools.iter().sum::<f32>() + more.unwrap_or(0.0) + TB_GAP * n.saturating_sub(1) as f32;
        let w = (2.0 * TB_PAD_X + inner + 1.0).ceil();
        widths.push(w);
        tools7.push(tools);
        mores.push(more);
    }
    let mut my_widths: Vec<f32> = Vec::new();
    let mut my_tools: Vec<Vec<f32>> = Vec::new();
    for labels in my_labels {
        let tools: Vec<f32> = labels.iter().map(|l| tool_w(ui, l)).collect();
        let inner: f32 = tools.iter().sum::<f32>() + TB_GAP * tools.len().saturating_sub(1) as f32;
        let w = (2.0 * TB_PAD_X + inner + 1.0).ceil();
        my_widths.push(w);
        my_tools.push(tools);
    }
    let mut all = widths.clone();
    all.extend(my_widths.iter().copied());
    let dock = crate::workspace::dock(setting, width, &all, TB_GROUP_H);
    let mut slots = dock.slots.iter();
    let groups = tools7
        .into_iter()
        .zip(mores)
        .filter_map(|(tools, more)| {
            let s = slots.next()?;
            Some(TbGroup { pos: Pos2::new(s.at.0, s.at.1), width: s.w, tools, more })
        })
        .collect();
    let my = my_tools
        .into_iter()
        .filter_map(|tools| {
            let s = slots.next()?;
            Some(TbGroup { pos: Pos2::new(s.at.0, s.at.1), width: s.w, tools, more: None })
        })
        .collect();
    let last = dock.slots.last();
    let (px, py) = last.map_or((0.0, 0.0), |s| (s.at.0 + s.w + 8.0, s.at.1));
    let content_w = dock.content_w.max(px + 150.0);
    TbLayout { groups, my, picker: Pos2::new(px, py), height: dock.height + 1.5, scroll: dock.scroll, content_w, rows: dock.rows }
}

/// One 0.7 toolbar button in `r` (shell.rs [`crate::shell::tool_button`]).
#[allow(clippy::too_many_arguments)]
fn tool07(
    ui: &mut egui::Ui,
    tk: &crate::theme::Tokens,
    r: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    icon: &str,
    label: &str,
    app: Color32,
    pressed: bool,
) -> egui::Response {
    let id = ui.make_persistent_id(id);
    crate::shell::tool_button(ui, tk, r, id, icon, label, app, pressed, true)
}

/// A menu entry (label, key on the right): 0.7's `.cc-menu-list button` (238 × 34, 14 px; the key in a 12 px cap).
fn menu_entry(ui: &mut egui::Ui, tk: &crate::theme::Tokens, icon: Option<&str>, label: &str, key: &str) -> egui::Response {
    let w = 238.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, f32::from(tk.radius), tk.panel_darker);
    }
    let ink = tk.text;
    let mut x = rect.left() + 12.0;
    if let Some(i) = icon {
        paint_icon(ui.painter(), Rect::from_min_size(Pos2::new(x, rect.center().y - 8.0), Vec2::splat(16.0)), i, ink);
        x += 24.0;
    }
    ui.painter().text(Pos2::new(x, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(14.0), ink);
    if !key.is_empty() {
        let g = ui.painter().layout_no_wrap(key.to_string(), egui::FontId::proportional(12.0), tk.text_dim);
        let kr = Rect::from_min_size(
            Pos2::new(rect.right() - 12.0 - g.size().x - 2.0, rect.center().y - 9.5),
            Vec2::new(g.size().x + 2.0, 19.0),
        );
        ui.painter().galley(Pos2::new(kr.left() + 1.0, kr.center().y - g.size().y / 2.0), g, tk.text_dim);
    }
    resp
}

/// What the person clicked in the bar this frame.
enum Click {
    Cmd(&'static str, String),
    Toggle(String),
    Tab(usize),
    Style(String),
    SaveAs(&'static str),
    /// a My tools button (its id)
    MyTool(String),
}

/// Show a popup menu under `anchor` when `key` is open.
fn popup(ui: &egui::Ui, bar: &Bar, key: &str, anchor: Rect, tk: &crate::theme::Tokens, add: impl FnOnce(&mut egui::Ui)) -> Option<Rect> {
    if bar.open.as_deref() != Some(key) {
        return None;
    }
    let r = egui::Area::new(ui.make_persistent_id(("cc-in-menu", key)))
        .fixed_pos(anchor.left_bottom() + Vec2::new(0.0, 2.0))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(tk.panel)
                .stroke(Stroke::new(1.0, tk.rule))
                .corner_radius(tk.radius)
                .inner_margin(egui::Margin::symmetric(1, 4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    add(ui);
                });
        });
    Some(r.response.rect)
}

fn sep(ui: &mut egui::Ui, tk: &crate::theme::Tokens) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(238.0, 9.0), egui::Sense::hover());
    ui.painter()
        .line_segment([Pos2::new(r.left() + 4.0, r.center().y), Pos2::new(r.right() - 4.0, r.center().y)], Stroke::new(1.0, tk.divider));
}

/// The bar over the drafting editor: the chosen style's toolbar or ribbon.
pub fn bar(app: &mut UiApp, ui: &mut egui::Ui) {
    // S8b: the classic workspace is a presentation of its own (text menus, docked rows, tear-off floats). It draws
    // from the same `TOOLBAR`/`COMMANDS` tables the styles do; the ribbon presentation stays exactly as it was.
    if crate::workspace::Mode::parse(&app.cadset.presentation).unwrap_or_default() == crate::workspace::Mode::Classic {
        return classic_bar(app, ui);
    }
    let tk = app.tokens;
    // a layout file in the Pro skin (wsfile.rs): the File tab is filled, and its title bar block takes the quick commands
    let ws = app.workspace().filter(|w| w.pro());
    let (pro, pro_titlebar, pro_accent) = (ws.is_some(), ws.is_some_and(|w| w.has("titlebar")), tk.app(app.active_app()));
    let prof = app.input_profile();
    // the label of a command in the style, and its first key in the style (tooltips, menus)
    let lab = |id: &str| crate::inputdlg::tx(&prof.label_key(id));
    let keys = cc_engine::inputprof::bindings(&prof);
    let key_of = |id: &str| keys.0.iter().find(|(_, c)| c == id).map(|(k, _)| cc_engine::inputprof::show_seq(k)).unwrap_or_default();
    let styles: Vec<(String, String)> =
        registry().styles.iter().chain(app.ribbon.st.custom.iter()).map(|p| (p.id.clone(), crate::inputdlg::name_of(p))).collect();
    let cur_style = app.ribbon.st.style.clone();
    let menus = prof.menus.clone().unwrap_or_default();
    let tabs = prof.tabs.clone().unwrap_or_default();
    let quick = prof.quick.clone().unwrap_or_default();
    let quickbar = prof.bar.clone().unwrap_or_default();
    let running = app.editor.as_ref().and_then(|e| e.eng.running());
    let pressed = |c: &str| {
        let first = c.split(' ').next().unwrap_or("");
        running.is_some_and(|r| cc_engine::cmd::lookup(first).is_some_and(|d| d.name == r))
    };
    let frame_no = ui.ctx().cumulative_frame_nr();
    let mut click: Option<Click> = None;
    let mut menu_rects: Vec<Rect> = Vec::new();
    let bar_state = app.ribbon.clone();
    let toggle = |key: String, click: &mut Option<Click>| {
        *click = Some(Click::Toggle(key));
    };
    let app_c = tk.app(app.active_app());
    // My tools (mytoolsdlg.rs): groups of buttons of one's own, after the app's own (each with its PNG icon, if any)
    let my = crate::mytoolsdlg::bar_items(app, ui.ctx());
    let my_tab = tabs.len();
    let my_labels: Vec<Vec<String>> = my.iter().map(|(_, tools)| tools.iter().map(|t| t.1.clone()).collect()).collect();
    let tb_layout =
        toolbar_layout(ui, ui.available_width(), &my_labels, crate::layout::Rows::parse(&app.cadset.toolbar_rows).unwrap_or_default());
    let height = match prof.layout.as_str() {
        "toolbar" => tb_layout.height,
        "menubar" => 62.0,
        _ => 116.0,
    };
    let margin = if prof.layout == "toolbar" { egui::Margin::ZERO } else { egui::Margin::symmetric(6, 2) };
    let pro_sk = crate::wsfile::pro_skin(app.preset.is_dark());
    let bar_fill = if pro { pro_sk.band } else { tk.app_bar };
    egui::Panel::top("cc_inbar").exact_size(height).frame(egui::Frame::new().fill(bar_fill).inner_margin(margin)).show(ui, |ui| {
        let full = ui.max_rect().expand2(Vec2::new(6.0, 2.0));
        if pro {
            // the Pro skin: the tab row on the bar colour, the panels on the band, a hairline under the ribbon
            ui.painter().rect_filled(Rect::from_min_max(full.left_top(), Pos2::new(full.right(), full.top() + 28.0)), 0.0, pro_sk.bar);
            ui.painter().line_segment(
                [Pos2::new(full.left(), full.bottom() - 0.5), Pos2::new(full.right(), full.bottom() - 0.5)],
                Stroke::new(1.0, pro_sk.line),
            );
        } else {
            // 0.7: a 1.5 px ink rule under the bar
            ui.painter().line_segment(
                [Pos2::new(full.left(), full.bottom() - 0.75), Pos2::new(full.right(), full.bottom() - 0.75)],
                Stroke::new(1.5, tk.rule),
            );
        }
        if prof.layout == "toolbar" {
            // 0.7's toolbar: the groups wrap onto as many rows as the window needs (cadcraft.css `.cc-tools`)
            let base = ui.max_rect().min;
            for (gi, (g, at)) in TOOLBAR.iter().zip(&tb_layout.groups).enumerate() {
                let gl = group_label(g.key);
                let gr = Rect::from_min_size(base + at.pos.to_vec2(), Vec2::new(at.width, TB_GROUP_H));
                let p = ui.painter();
                p.text(gr.min + Vec2::new(TB_PAD_X + 3.2, 5.0), egui::Align2::LEFT_TOP, &gl, crate::theme::semi(12.0), tk.text_dim);
                p.line_segment(
                    [Pos2::new(gr.right() - 0.5, gr.top()), Pos2::new(gr.right() - 0.5, gr.bottom())],
                    Stroke::new(1.0, tk.line),
                );
                let mut x = gr.left() + TB_PAD_X;
                let y = gr.top() + 26.0;
                for ((cmd, icon, lk, tk2), w) in g.tools.iter().zip(&at.tools) {
                    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(*w, 48.0));
                    x += w + TB_GAP;
                    let label = lang_text(lk, &[]);
                    let resp = tool07(ui, &tk, r, ("cc-tool", gi, *cmd), icon, &label, app_c, pressed(cmd));
                    crate::tips::two_stage(
                        ui,
                        &resp,
                        ui.make_persistent_id(("cc-tip", gi, *cmd)),
                        &label,
                        &[],
                        Some(cmd),
                        &lang_text(tk2, &[]),
                    );
                    if resp.clicked() {
                        click = Some(Click::Cmd(cmd, label));
                    }
                }
                // the group's More (or the Edit / Parametric menu): three dots over the word
                let more = if !g.more.is_empty() {
                    Some((
                        format!("more:{}", g.key),
                        lang_text("toolbar.more", &[]),
                        lang_text("toolbar.more.title", &[("group", gl.clone())]),
                        g.more,
                    ))
                } else {
                    g.menu.map(|(ml, mt, _list, items)| (format!("menu:{}", g.key), lang_text(ml, &[]), lang_text(mt, &[]), items))
                };
                if let (Some((key, ml, mt, items)), Some(w)) = (more, at.more) {
                    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 48.0));
                    let open = bar_state.open.as_deref() == Some(key.as_str());
                    let resp = tool07(ui, &tk, r, ("cc-more", gi, 0), "three-dots", &ml, app_c, open);
                    crate::tips::two_stage(ui, &resp, ui.make_persistent_id(("cc-more-tip", gi, 0)), &ml, &[], None, &mt);
                    if resp.clicked() {
                        toggle(key.clone(), &mut click);
                    }
                    if let Some(mr) = popup(ui, &bar_state, &key, resp.rect, &tk, |ui| {
                        for (cmd, lk, kk) in items {
                            if *cmd == "-" {
                                sep(ui, &tk);
                            } else if menu_entry(ui, &tk, None, &lang_text(lk, &[]), kk).clicked() {
                                click = Some(Click::Cmd(cmd, lang_text(lk, &[])));
                            }
                        }
                    }) {
                        menu_rects.push(mr.union(resp.rect));
                    }
                }
            }
            // My tools' groups, drawn as the app's own (their picture, or a star, in the icon's place)
            for (gi, ((gname, tools), at)) in my.iter().zip(&tb_layout.my).enumerate() {
                let gr = Rect::from_min_size(base + at.pos.to_vec2(), Vec2::new(at.width, TB_GROUP_H));
                let p = ui.painter();
                p.text(gr.min + Vec2::new(TB_PAD_X + 3.2, 5.0), egui::Align2::LEFT_TOP, gname, crate::theme::semi(12.0), tk.text_dim);
                p.line_segment(
                    [Pos2::new(gr.right() - 0.5, gr.top()), Pos2::new(gr.right() - 0.5, gr.bottom())],
                    Stroke::new(1.0, tk.line),
                );
                let mut x = gr.left() + TB_PAD_X;
                for ((id, label, tip, tex), w) in tools.iter().zip(&at.tools) {
                    let r = Rect::from_min_size(Pos2::new(x, gr.top() + 26.0), Vec2::new(*w, 48.0));
                    x += w + TB_GAP;
                    let resp = tool07(ui, &tk, r, ("cc-my", gi, id.as_str()), if tex.is_some() { "" } else { "star" }, label, app_c, false);
                    crate::tips::two_stage(ui, &resp, ui.make_persistent_id(("cc-my-tip", gi, id.as_str())), label, &[], None, tip);
                    if let Some(t) = tex {
                        let at = Rect::from_min_size(Pos2::new(r.center().x - 9.0, r.top() + 5.0), Vec2::splat(18.0));
                        ui.painter().image(*t, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    if resp.clicked() {
                        click = Some(Click::MyTool(id.clone()));
                    }
                }
            }
            // the style chooser after the last group (0.5 keeps it in Settings › Menus, keys and mouse; there too)
            let sr = Rect::from_min_size(base + tb_layout.picker.to_vec2(), Vec2::new(140.0, TB_GROUP_H));
            ui.scope_builder(egui::UiBuilder::new().max_rect(sr).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                style_picker(ui, &tk, &styles, &cur_style, &mut click);
            });
        } else if prof.layout == "menubar" {
            // a menu bar (a person's own style): the menus, then the quick row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (mi, m) in menus.iter().enumerate() {
                    let key = format!("mb:{mi}");
                    let open = bar_state.open.as_deref() == Some(key.as_str());
                    let r = ui.add(
                        egui::Button::new(RichText::new(crate::inputdlg::tx(&m.label)).color(if open { tk.text_strong } else { tk.text }))
                            .fill(if open { tk.accent } else { tk.app_bar })
                            .min_size(Vec2::new(0.0, 22.0)),
                    );
                    if r.clicked() {
                        toggle(key.clone(), &mut click);
                    }
                    if let Some(mr) = popup(ui, &bar_state, &key, r.rect, &tk, |ui| {
                        let mut last_sep = true;
                        for x in &m.items {
                            if x == "-" {
                                if !last_sep {
                                    sep(ui, &tk);
                                    last_sep = true;
                                }
                                continue;
                            }
                            let Some(c) = cmd(x).filter(|c| !c.optional) else { continue };
                            if menu_entry(ui, &tk, Some(c.icon), &lab(x), &key_of(x)).clicked() {
                                click = Some(Click::Cmd(c.cmd, lab(x)));
                            }
                            last_sep = false;
                        }
                    }) {
                        menu_rects.push(mr.union(r.rect));
                    }
                }
                if !my.is_empty() {
                    let key = "mb:more".to_string();
                    let open = bar_state.open.as_deref() == Some(key.as_str());
                    let r = ui.add(
                        egui::Button::new(RichText::new(crate::lang::shell("shell.input.more", &[])).color(if open {
                            tk.text_strong
                        } else {
                            tk.text
                        }))
                        .fill(if open { tk.accent } else { tk.app_bar })
                        .min_size(Vec2::new(0.0, 22.0)),
                    );
                    if r.clicked() {
                        toggle(key.clone(), &mut click);
                    }
                    if let Some(mr) = popup(ui, &bar_state, &key, r.rect, &tk, |ui| {
                        for (_, tools) in &my {
                            for (id, label, _, _) in tools {
                                if menu_entry(ui, &tk, Some("star"), label, "").clicked() {
                                    click = Some(Click::MyTool(id.clone()));
                                }
                            }
                        }
                    }) {
                        menu_rects.push(mr.union(r.rect));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    style_picker(ui, &tk, &styles, &cur_style, &mut click);
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for x in &quickbar {
                    if x == "-" {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(9.0, 24.0), egui::Sense::hover());
                        ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, tk.divider));
                        continue;
                    }
                    let Some(c) = cmd(x).filter(|c| !c.optional) else { continue };
                    let k = key_of(x);
                    let tip = if k.is_empty() { lab(x) } else { format!("{} ({k})", lab(x)) };
                    let r = tool_button(ui, &tk, c.icon, "", false, true, pressed(c.cmd)).on_hover_text(tip);
                    if r.clicked() {
                        click = Some(Click::Cmd(c.cmd, lab(x)));
                    }
                }
            });
        } else {
            // head: File menu · tabs · quick buttons (on the right)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if let Some(fm) = menus.first() {
                    let items = &fm.items;
                    let open = bar_state.open.as_deref() == Some("file");
                    let txt = RichText::new(crate::inputdlg::tx(&fm.label)).strong().family(crate::theme::bold_family()).color(if open {
                        tk.text_strong
                    } else {
                        tk.text
                    });
                    // the Pro skin fills the File tab with the app's colour (wsfile.rs; "yes fill the File tab")
                    let r = if pro {
                        let fill = crate::wsfile::pro_file(pro_accent);
                        let txt = RichText::new(crate::inputdlg::tx(&fm.label))
                            .strong()
                            .family(crate::theme::bold_family())
                            .color(Color32::WHITE);
                        ui.add(egui::Button::new(txt).fill(fill).stroke(Stroke::NONE).min_size(Vec2::new(56.0, 24.0)))
                    } else {
                        ui.add(egui::Button::new(txt).fill(if open { tk.accent } else { tk.panel_darker }).min_size(Vec2::new(48.0, 22.0)))
                    };
                    if r.clicked() {
                        toggle("file".into(), &mut click);
                    }
                    if let Some(mr) = popup(ui, &bar_state, "file", r.rect, &tk, |ui| {
                        let mut last_sep = true;
                        for x in items {
                            if x == "-" {
                                if !last_sep {
                                    sep(ui, &tk);
                                    last_sep = true;
                                }
                                continue;
                            }
                            let Some(c) = cmd(x) else { continue };
                            if menu_entry(ui, &tk, Some(c.icon), &lab(x), &key_of(x)).clicked() {
                                click = Some(Click::Cmd(c.cmd, lab(x)));
                            }
                            last_sep = false;
                        }
                    }) {
                        menu_rects.push(mr.union(r.rect));
                    }
                }
                ui.add_space(6.0);
                for (i, tb) in tabs.iter().enumerate() {
                    let on = i == bar_state.st.tab;
                    let txt = RichText::new(crate::inputdlg::tx(&tb.label)).size(12.0).color(if on { tk.text_strong } else { tk.text_dim });
                    ui.add_space(4.0);
                    let r = ui.add(egui::Button::new(txt).frame(false).min_size(Vec2::new(0.0, 22.0)));
                    ui.add_space(4.0);
                    if on {
                        ui.painter().line_segment([r.rect.left_bottom(), r.rect.right_bottom()], Stroke::new(2.0, tk.accent));
                    }
                    if r.clicked() {
                        click = Some(Click::Tab(i));
                    }
                }
                if !my.is_empty() {
                    let on = bar_state.st.tab == my_tab;
                    let txt = RichText::new(crate::lang::shell("shell.input.addons", &[])).size(12.0).color(if on {
                        tk.text_strong
                    } else {
                        tk.text_dim
                    });
                    ui.add_space(4.0);
                    let r = ui.add(egui::Button::new(txt).frame(false).min_size(Vec2::new(0.0, 22.0)));
                    ui.add_space(4.0);
                    if on {
                        ui.painter().line_segment([r.rect.left_bottom(), r.rect.right_bottom()], Stroke::new(2.0, tk.accent));
                    }
                    if r.clicked() {
                        click = Some(Click::Tab(my_tab));
                    }
                }
                // a layout with a title bar block carries the quick commands there, and names the style itself
                if !pro_titlebar {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        style_picker(ui, &tk, &styles, &cur_style, &mut click);
                        for x in quick.iter().rev() {
                            let Some(c) = cmd(x) else { continue };
                            let k = key_of(x);
                            let tip = if k.is_empty() { lab(x) } else { format!("{} ({k})", lab(x)) };
                            let r = tool_button(ui, &tk, c.icon, "", false, true, false).on_hover_text(tip);
                            if r.clicked() {
                                click = Some(Click::Cmd(c.cmd, lab(x)));
                            }
                        }
                    });
                }
            });
            // body: the open tab's panels
            let tab = tabs.get(bar_state.st.tab).or_else(|| tabs.first());
            egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if !my.is_empty() && bar_state.st.tab == my_tab {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 1.0;
                                for (_, tools) in &my {
                                    for (id, label, tip, tex) in tools {
                                        let r = tool_button(ui, &tk, if tex.is_some() { "" } else { "star" }, label, true, false, false)
                                            .on_hover_text(tip);
                                        if let Some(t) = tex {
                                            let at = Rect::from_center_size(
                                                Pos2::new(r.rect.center().x, r.rect.top() + 14.0),
                                                Vec2::splat(20.0),
                                            );
                                            ui.painter().image(*t, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                        }
                                        if r.clicked() {
                                            click = Some(Click::MyTool(id.clone()));
                                        }
                                    }
                                }
                            });
                            let w = ui.min_rect().width();
                            ui.allocate_ui_with_layout(Vec2::new(w, 14.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                                ui.label(RichText::new(crate::lang::shell("shell.input.addons", &[])).size(10.0).color(tk.text_dim));
                            });
                        });
                    }
                    let tab = if !my.is_empty() && bar_state.st.tab == my_tab { None } else { tab };
                    for pn in tab.map_or(&[][..], |t| t.panels.as_slice()) {
                        let (pl, items) = (&pn.label, &pn.items);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 1.0;
                                for x in items {
                                    // app-input-ui.js: an optional command whose button is not there (the 3D group,
                                    // Open in ModelCraft) is left out
                                    let Some(c) = cmd(x).filter(|c| !c.optional) else { continue };
                                    let k = key_of(x);
                                    let tip = if k.is_empty() { lab(x) } else { format!("{} ({k})", lab(x)) };
                                    let r = tool_button(ui, &tk, c.icon, &lab(x), true, false, pressed(c.cmd)).on_hover_text(tip);
                                    if r.clicked() {
                                        click = Some(Click::Cmd(c.cmd, lab(x)));
                                    }
                                }
                            });
                            let w = ui.min_rect().width();
                            ui.allocate_ui_with_layout(Vec2::new(w, 14.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                                ui.label(RichText::new(crate::inputdlg::tx(pl)).size(10.0).color(tk.text_dim));
                            });
                        });
                        let (r, _) = ui.allocate_exact_size(Vec2::new(9.0, 68.0), egui::Sense::hover());
                        ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, tk.divider));
                    }
                });
            });
        }
    });
    // Save as: the formats (the JS asks in its own dialog)
    if bar_state.open.as_deref() == Some("saveas") {
        let anchor = Rect::from_min_size(ui.max_rect().left_top() + Vec2::new(8.0, 40.0), Vec2::ZERO);
        if let Some(mr) = popup(ui, &bar_state, "saveas", anchor, &tk, |ui| {
            for f in cc_io_cad::SAVE_FORMATS {
                let l = match *f {
                    "dxf2000" => "DXF 2000".to_string(),
                    "dxf12" => "DXF R12".to_string(),
                    v => format!("DWG {v}"),
                };
                if menu_entry(ui, &tk, None, &l, "").clicked() {
                    click = Some(Click::SaveAs(f));
                }
            }
        }) {
            menu_rects.push(mr);
        }
    }
    finish_click(app, ui, click, &menu_rects, frame_no);
}

/// A click this frame: a menu opened or closed, a command run, a tab chosen. (Outside-click closing and the frame
/// bookkeeping are the same for the ribbon bar and the classic one, so one function does both.)
fn finish_click(app: &mut UiApp, ui: &egui::Ui, click: Option<Click>, menu_rects: &[Rect], frame_no: u64) {
    // a click outside an open menu closes it (not the click that opened it)
    if app.ribbon.open.is_some() && click.is_none() && app.ribbon.opened_at != frame_no && app.ribbon.opened_at != u64::MAX {
        let outside = ui
            .ctx()
            .input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !menu_rects.iter().any(|r| r.contains(p))));
        if outside || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
            app.ribbon.open = None;
        }
    }
    if app.ribbon.opened_at == u64::MAX {
        app.ribbon.opened_at = frame_no;
    }
    let r = match click {
        None => Ok(()),
        Some(Click::Cmd(c, l)) => press(app, c, &l),
        Some(Click::Toggle(key)) => {
            if app.ribbon.open.as_deref() == Some(key.as_str()) {
                app.ribbon.open = None;
            } else {
                app.ribbon.open = Some(key);
                app.ribbon.opened_at = frame_no;
            }
            Ok(())
        }
        Some(Click::Tab(i)) => run(app, "input.tab", &Params { index: Some(i), ..Default::default() }),
        Some(Click::Style(s)) => run(app, "input.style", &Params { name: Some(s), ..Default::default() }),
        Some(Click::SaveAs(f)) => run(app, "input.saveas", &Params { name: Some(f.into()), ..Default::default() }),
        Some(Click::MyTool(id)) => crate::mytoolsdlg::run(app, "mytools.run", &Params { name: Some(id), ..Default::default() }),
    };
    if let Err(e) = r {
        app.error = Some(e);
    }
}

/// One thing the classic dock did this frame: applied to the workspace state after the panel is drawn, so the drawing
/// code only reads (the panel's closure cannot hold the app mutably while it draws).
enum WsEvt {
    /// a press on group `g`'s grip: pointer, and the group's top-left
    Begin(usize, (f32, f32), (f32, f32)),
    /// the grip is being dragged: pointer
    Move(usize, (f32, f32)),
    End,
    /// a floating bar was closed
    Close(usize),
    /// a floating bar's title moved it by this delta
    FloatMove(usize, (f32, f32)),
}

/// The classic workspace's bar: the text menu bar over the docked toolbar rows (`workspace::menus`, `TOOLBAR`), from
/// the same command tables the ribbon draws. A group's title is its grip: dragging it tears the group into a bar that
/// floats inside the window (S8b); closing the float docks it again.
fn classic_bar(app: &mut UiApp, ui: &mut egui::Ui) {
    let tk = app.tokens;
    let app_c = tk.app(app.active_app());
    let running = app.editor.as_ref().and_then(|e| e.eng.running());
    let pressed = move |c: &str| {
        let first = c.split(' ').next().unwrap_or("");
        running.is_some_and(|r| cc_engine::cmd::lookup(first).is_some_and(|d| d.name == r))
    };
    let setting = crate::layout::Rows::parse(&app.cadset.toolbar_rows).unwrap_or_default();
    let my = crate::mytoolsdlg::bar_items(app, ui.ctx());
    let my_labels: Vec<Vec<String>> = my.iter().map(|(_, tools)| tools.iter().map(|t| t.1.clone()).collect()).collect();
    let tb = toolbar_layout(ui, ui.available_width(), &my_labels, setting);
    let height = crate::workspace::MENU_ROW_H + tb.height;
    let frame_no = ui.ctx().cumulative_frame_nr();
    let menus = crate::workspace::menus();
    let bar_state = app.ribbon.clone();
    let torn: Vec<usize> = app.workspace.torn.iter().map(|t| t.group).collect();
    let pointer = ui.ctx().input(|i| i.pointer.interact_pos()).map(|p| (p.x, p.y));
    let mut click: Option<Click> = None;
    let mut menu_rects: Vec<Rect> = Vec::new();
    let mut evts: Vec<WsEvt> = Vec::new();
    egui::Panel::top("cc_inbar").exact_size(height).frame(egui::Frame::new().fill(tk.app_bar)).show(ui, |ui| {
        // the text menu bar: one title per toolbar group, so a tool cannot be in the dock and missing from the menu
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (mi, m) in menus.iter().enumerate() {
                let key = format!("cm:{mi}");
                let open = bar_state.open.as_deref() == Some(key.as_str());
                let title = group_label(m.group);
                let r = ui.add(
                    egui::Button::new(RichText::new(title).color(if open { tk.text_strong } else { tk.text }))
                        .fill(if open { tk.accent } else { tk.app_bar })
                        .min_size(Vec2::new(0.0, crate::workspace::MENU_ROW_H - 4.0)),
                );
                if r.clicked() {
                    click = Some(Click::Toggle(key.clone()));
                }
                if let Some(mr) = popup(ui, &bar_state, &key, r.rect, &tk, |ui| {
                    for it in &m.items {
                        if it.is_separator() {
                            sep(ui, &tk);
                            continue;
                        }
                        let label = match it.label_key {
                            Some(k) => lang_text(k, &[]),
                            None => lang_text(&format!("input.cmd.{}", it.action), &[]),
                        };
                        if menu_entry(ui, &tk, None, &label, it.key).clicked() {
                            click = Some(Click::Cmd(it.action, label));
                        }
                    }
                }) {
                    menu_rects.push(mr.union(r.rect));
                }
            }
        });
        // the row's rule, then the dock below it
        let region = ui.available_rect_before_wrap();
        let base = region.min;
        ui.painter().line_segment(
            [Pos2::new(ui.max_rect().left(), base.y - 0.75), Pos2::new(ui.max_rect().right(), base.y - 0.75)],
            Stroke::new(1.0, tk.rule),
        );
        if tb.scroll {
            // 2 rows / 1 row (or a group wider than the window): the bar scrolls sideways, as the setting says
            egui::ScrollArea::horizontal().id_salt("cc-classic-scroll").auto_shrink([false, false]).show(ui, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(tb.content_w.max(ui.available_width()), tb.height), egui::Sense::hover());
                classic_dock(
                    ui,
                    &tk,
                    app_c,
                    &pressed,
                    &tb,
                    &my,
                    rect.min,
                    &torn,
                    &bar_state,
                    &mut menu_rects,
                    &mut click,
                    &mut evts,
                    pointer,
                );
            });
        } else {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), tb.height), egui::Sense::hover());
            classic_dock(ui, &tk, app_c, &pressed, &tb, &my, rect.min, &torn, &bar_state, &mut menu_rects, &mut click, &mut evts, pointer);
        }
    });
    // the floats live over everything, inside the window; their drags are applied here, after the panel's borrow ended
    let floats = app.workspace.torn.clone();
    let bounds = ui.ctx().content_rect();
    for t in &floats {
        let Some(g) = TOOLBAR.get(t.group) else { continue };
        let mut close = false;
        let mut delta = (0.0_f32, 0.0_f32);
        egui::Area::new(egui::Id::unique(("cc-float", t.group)))
            .fixed_pos(Pos2::new(t.pos.0, t.pos.1))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(tk.panel)
                    .stroke(Stroke::new(1.0, tk.rule))
                    .corner_radius(tk.radius)
                    .inner_margin(egui::Margin::symmetric(4, 3))
                    .show(ui, |ui| {
                        ui.set_width(crate::workspace::FLOAT_W - 8.0);
                        ui.horizontal(|ui| {
                            let title = ui.add(
                                egui::Label::new(RichText::new(group_label(g.key)).strong().size(12.0).color(tk.text_dim))
                                    .sense(egui::Sense::drag()),
                            );
                            if title.dragged() {
                                let d = title.drag_delta();
                                delta = (d.x, d.y);
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("x").clicked() {
                                    close = true;
                                }
                            });
                        });
                        let (row, _) = ui.allocate_exact_size(
                            Vec2::new(crate::workspace::FLOAT_W - 16.0, crate::shell::TB_GROUP_H - 24.0),
                            egui::Sense::hover(),
                        );
                        let mut x = row.left() + TB_PAD_X;
                        for (cmd, icon, lk, _tip) in g.tools {
                            let label = lang_text(lk, &[]);
                            let w = tool_w(ui, &label);
                            let r = Rect::from_min_size(Pos2::new(x, row.top() + 2.0), Vec2::new(w, 48.0));
                            x += w + TB_GAP;
                            let resp = tool07(ui, &tk, r, ("cc-float-tool", t.group, *cmd), icon, &label, app_c, pressed(cmd));
                            if resp.clicked() {
                                click = Some(Click::Cmd(cmd, label));
                            }
                        }
                    });
            });
        if close {
            evts.push(WsEvt::Close(t.group));
        }
        if delta != (0.0, 0.0) {
            evts.push(WsEvt::FloatMove(t.group, delta));
        }
    }
    for e in evts {
        match e {
            WsEvt::Begin(g, p, o) => app.workspace.begin(g, p, o),
            WsEvt::Move(_g, p) => {
                app.workspace.drag_to(p, bounds);
            }
            WsEvt::End => app.workspace.end(),
            WsEvt::Close(g) => app.workspace.close(g),
            WsEvt::FloatMove(g, d) => app.workspace.move_by(g, d, bounds),
        }
    }
    // a window that shrank since the last frame pulls its floats back in
    app.workspace.clamp_all(bounds);
    finish_click(app, ui, click, &menu_rects, frame_no);
}

/// Lay the classic dock's groups out in `base`: each group's title is a drag grip, its buttons run commands.
#[allow(clippy::too_many_arguments)]
fn classic_dock(
    ui: &mut egui::Ui,
    tk: &crate::theme::Tokens,
    app_c: Color32,
    pressed: &dyn Fn(&str) -> bool,
    tb: &TbLayout,
    my: &[MyGroup],
    base: Pos2,
    torn: &[usize],
    bar_state: &Bar,
    menu_rects: &mut Vec<Rect>,
    click: &mut Option<Click>,
    evts: &mut Vec<WsEvt>,
    pointer: Option<(f32, f32)>,
) {
    for (gi, (g, at)) in TOOLBAR.iter().zip(&tb.groups).enumerate() {
        if torn.contains(&gi) {
            continue;
        }
        let gr = Rect::from_min_size(base + at.pos.to_vec2(), Vec2::new(at.width, crate::shell::TB_GROUP_H));
        // the grip is the title strip: press here and drag to tear the group off its dock
        let grip = Rect::from_min_size(gr.min, Vec2::new(at.width, crate::workspace::GRIP_H));
        let resp = ui.interact(grip, ui.make_persistent_id(("cc-grip", gi)), egui::Sense::drag());
        if resp.drag_started()
            && let Some(p) = pointer
        {
            evts.push(WsEvt::Begin(gi, p, (gr.left(), gr.top())));
        }
        if resp.dragged()
            && let Some(p) = pointer
        {
            evts.push(WsEvt::Move(gi, p));
        }
        if resp.drag_stopped() {
            evts.push(WsEvt::End);
        }
        let p = ui.painter();
        p.text(gr.min + Vec2::new(TB_PAD_X + 3.2, 5.0), egui::Align2::LEFT_TOP, group_label(g.key), crate::theme::semi(12.0), tk.text_dim);
        p.line_segment([Pos2::new(gr.right() - 0.5, gr.top()), Pos2::new(gr.right() - 0.5, gr.bottom())], Stroke::new(1.0, tk.line));
        let mut x = gr.left() + TB_PAD_X;
        let y = gr.top() + 26.0;
        for ((cmd, icon, lk, tk2), w) in g.tools.iter().zip(&at.tools) {
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(*w, 48.0));
            x += w + TB_GAP;
            let label = lang_text(lk, &[]);
            let resp = tool07(ui, tk, r, ("cc-tool", gi, *cmd), icon, &label, app_c, pressed(cmd));
            crate::tips::two_stage(ui, &resp, ui.make_persistent_id(("cc-tip", gi, *cmd)), &label, &[], Some(cmd), &lang_text(tk2, &[]));
            if resp.clicked() {
                *click = Some(Click::Cmd(cmd, label));
            }
        }
        let more = if !g.more.is_empty() {
            Some((
                format!("more:{}", g.key),
                lang_text("toolbar.more", &[]),
                lang_text("toolbar.more.title", &[("group", group_label(g.key))]),
                g.more,
            ))
        } else {
            g.menu.map(|(ml, mt, _list, items)| (format!("menu:{}", g.key), lang_text(ml, &[]), lang_text(mt, &[]), items))
        };
        if let (Some((key, ml, mt, items)), Some(w)) = (more, at.more) {
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 48.0));
            let open = bar_state.open.as_deref() == Some(key.as_str());
            let resp = tool07(ui, tk, r, ("cc-more", gi, 0), "three-dots", &ml, app_c, open);
            crate::tips::two_stage(ui, &resp, ui.make_persistent_id(("cc-more-tip", gi, 0)), &ml, &[], None, &mt);
            if resp.clicked() {
                *click = Some(Click::Toggle(key.clone()));
            }
            if let Some(mr) = popup(ui, bar_state, &key, resp.rect, tk, |ui| {
                for (cmd, lk, kk) in items {
                    if *cmd == "-" {
                        sep(ui, tk);
                    } else if menu_entry(ui, tk, None, &lang_text(lk, &[]), kk).clicked() {
                        *click = Some(Click::Cmd(cmd, lang_text(lk, &[])));
                    }
                }
            }) {
                menu_rects.push(mr.union(resp.rect));
            }
        }
    }
    // My tools' groups after the app's own: their panel manages them, so they have no grip and do not tear
    for (gi, ((gname, tools), at)) in my.iter().zip(&tb.my).enumerate() {
        let gr = Rect::from_min_size(base + at.pos.to_vec2(), Vec2::new(at.width, crate::shell::TB_GROUP_H));
        let p = ui.painter();
        p.text(gr.min + Vec2::new(TB_PAD_X + 3.2, 5.0), egui::Align2::LEFT_TOP, gname, crate::theme::semi(12.0), tk.text_dim);
        p.line_segment([Pos2::new(gr.right() - 0.5, gr.top()), Pos2::new(gr.right() - 0.5, gr.bottom())], Stroke::new(1.0, tk.line));
        let mut x = gr.left() + TB_PAD_X;
        for ((id, label, tip, tex), w) in tools.iter().zip(&at.tools) {
            let r = Rect::from_min_size(Pos2::new(x, gr.top() + 26.0), Vec2::new(*w, 48.0));
            x += w + TB_GAP;
            let resp = tool07(ui, tk, r, ("cc-my", gi, id.as_str()), if tex.is_some() { "" } else { "star" }, label, app_c, false);
            crate::tips::two_stage(ui, &resp, ui.make_persistent_id(("cc-my-tip", gi, id.as_str())), label, &[], None, tip);
            if let Some(t) = tex {
                let at = Rect::from_min_size(Pos2::new(r.center().x - 9.0, r.top() + 5.0), Vec2::splat(18.0));
                ui.painter().image(*t, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            if resp.clicked() {
                *click = Some(Click::MyTool(id.clone()));
            }
        }
    }
}

/// The style chooser at the end of the bar (0.5 has it in Settings › Menus, keys and mouse; there too here).
fn style_picker(ui: &mut egui::Ui, tk: &crate::theme::Tokens, styles: &[(String, String)], cur: &str, click: &mut Option<Click>) {
    let name = styles.iter().find(|(id, _)| id == cur).map(|(_, n)| n.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt("cc-in-style")
        .selected_text(RichText::new(name).size(11.0).color(tk.text))
        .width(120.0)
        .show_ui(ui, |ui| {
            for (id, n) in styles {
                let hint = lang_text(&format!("input.style.{id}.hint"), &[]);
                let mut r = ui.selectable_label(id == cur, n);
                if !hint.starts_with("input.style.") {
                    r = r.on_hover_text(hint);
                }
                if r.clicked() {
                    *click = Some(Click::Style(id.clone()));
                }
            }
        })
        .response
        .on_hover_text(crate::lang::shell("shell.input.legend", &[]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_and_key_resolves() {
        let en = crate::edit::lang_en_pub();
        let mut ids: Vec<&str> = COMMANDS.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), COMMANDS.len(), "command ids are unique");
        for c in COMMANDS {
            assert!(en.has(&format!("input.cmd.{}", c.id)), "input.cmd.{}", c.id);
            assert!(GROUPS.contains(&c.group), "{}", c.group);
        }
        for st in STYLES {
            assert!(en.has(&format!("input.style.{}", st.id)));
            for (l, items) in st.menus {
                assert!(en.has(&format!("input.m.{l}")));
                for x in *items {
                    assert!(*x == "-" || cmd(x).is_some(), "{x}");
                }
            }
            for x in st.quick {
                assert!(cmd(x).is_some(), "{x}");
            }
            for (tl, panels) in st.tabs {
                assert!(en.has(&format!("input.m.{tl}")), "{tl}");
                for (pl, items) in *panels {
                    assert!(en.has(&format!("input.m.{pl}")), "{pl}");
                    for x in *items {
                        assert!(cmd(x).is_some(), "{x}");
                    }
                }
            }
            for (id, key) in st.labels {
                assert!(cmd(id).is_some() && en.has(key), "{id} {key}");
            }
        }
        for g in TOOLBAR {
            assert!(en.has(&format!("toolbar.group.{}", g.key.to_ascii_lowercase())));
            for (_, _, l, t) in g.tools {
                assert!(en.has(l) && en.has(t), "{l} {t}");
            }
            for (c, l, _) in g.more.iter().chain(g.menu.iter().flat_map(|m| m.3.iter())) {
                assert!(*c == "-" || en.has(l), "{l}");
            }
            if let Some((a, b, d, _)) = g.menu {
                assert!(en.has(a) && en.has(b) && en.has(d));
            }
        }
        assert_eq!(STYLE_ORDER.len(), STYLES.len());
    }

    #[test]
    fn buttons_run_through_the_command_line() {
        let mut app = UiApp::default();
        assert!(run(&mut app, "input.run", &Params { name: Some("draw.line".into()), ..Default::default() }).is_err());
        app.run("file.new", &Params::default()).unwrap_or_default();
        run(&mut app, "input.run", &Params { name: Some("draw.line".into()), ..Default::default() }).unwrap_or_default();
        assert_eq!(app.editor.as_ref().and_then(|e| e.eng.running()), Some("LINE"));
        // ZOOM E: ZOOM runs, E answers its prompt
        run(&mut app, "input.run", &Params { name: Some("view.extents".into()), ..Default::default() }).unwrap_or_default();
        assert_eq!(app.editor.as_ref().and_then(|e| e.eng.running()), None);
        // the grid is the shell's own (M17.1: view.js drawGrid, on at first); object snap tracking is not here yet
        run(&mut app, "input.run", &Params { name: Some("aids.grid".into()), ..Default::default() }).unwrap_or_default();
        assert_eq!(app.message, "Grid off");
        assert!(!app.look.grid);
        run(&mut app, "input.run", &Params { name: Some("aids.otrack".into()), ..Default::default() }).unwrap_or_default();
        assert!(app.message.ends_with(": it is not in this version."), "{}", app.message);
        run(&mut app, "input.style", &Params { name: Some("drafting".into()), ..Default::default() }).unwrap_or_default();
        assert!(run(&mut app, "input.tab", &Params { index: Some(7), ..Default::default() }).is_ok());
        assert!(run(&mut app, "input.tab", &Params { index: Some(8), ..Default::default() }).is_err());
        assert!(run(&mut app, "input.style", &Params { name: Some("nope".into()), ..Default::default() }).is_err());
        assert_eq!(app.ribbon.prefs()["style"], json!("drafting"));
        assert_eq!(app.ribbon.prefs()["tab"], json!(7));
        let mut b = Bar::default();
        b.load_prefs(&json!({"style": "ribbon", "tab": 3}));
        assert_eq!((b.st.style.as_str(), b.st.tab), ("ribbon", 3));
        b.load_prefs(&json!({"style": "bogus"}));
        assert_eq!(b.st.style, "cadcraft", "app-input.js readState: an unknown style is the app's own");
    }
}
