//! S10's two file commands: ETRANSMIT (ARCHIVE, ETR) and GISIMPORT (GIS, SHPIN). The reference's commands ask the host
//! for its dialog and print its "not available here" line when there is none; both are registered, and a host with the
//! hook opens it without a line.

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::{Doc, Entity};
use cc_cad_geom::geom::Bounds;
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::json;

#[derive(Default)]
struct Log {
    printed: Vec<String>,
    etransmit: bool,
    gis: bool,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().printed.push(s.into());
    }
    fn open_etransmit(&mut self) -> bool {
        self.0.borrow().etransmit
    }
    fn open_gis_import(&mut self) -> bool {
        self.0.borrow().gis
    }
    fn prompt(&mut self, _s: &str) {}
    fn cursor(&self) -> Option<P2> {
        Some(P2::new(0.0, 0.0))
    }
    fn selection(&self) -> Vec<u64> {
        Vec::new()
    }
    fn set_selection(&mut self, _ids: &[u64]) {}
    fn pick_at(&self, _doc: &Doc, _p: P2) -> Option<u64> {
        None
    }
    fn pick_window(&self, _doc: &Doc, _w: &Bounds, _crossing: bool) -> Vec<u64> {
        Vec::new()
    }
    fn preview(&mut self, _ents: Vec<Entity>) {}
    fn zoom_extents(&mut self) {}
    fn zoom_window(&mut self, _a: P2, _b: P2, _exact: bool) {}
}

fn lang() -> Lang {
    Lang::new(&json!({
        "cmd.echo": "Command: {name}",
        "cmd.unknown": "Unknown command \"{name}\". Type HELP for the list.",
        "etransmit.absent": "Pack is not available here.",
        "gisimp.absent": "GIS import is not available here."
    }))
}

fn engine(log: &Rc<RefCell<Log>>) -> Engine {
    Engine::new(Doc::new(), Box::new(Stub(Rc::clone(log))), lang())
}

#[test]
fn both_commands_are_registered_with_their_reference_aliases() {
    let log = Rc::new(RefCell::new(Log::default()));
    let mut e = engine(&log);
    for name in ["ETRANSMIT", "ARCHIVE", "ETR", "GISIMPORT", "GIS", "SHPIN"] {
        e.text(name);
        // an unknown command says so; these are known
        let printed = log.borrow().printed.clone();
        assert!(!printed.iter().any(|p| p.contains("Unknown command")), "{name}: {printed:?}");
    }
}

#[test]
fn without_a_host_dialog_the_reference_line_is_printed() {
    let log = Rc::new(RefCell::new(Log::default()));
    let mut e = engine(&log);
    e.text("ETRANSMIT");
    e.text("GISIMPORT");
    let printed = log.borrow().printed.clone();
    assert!(printed.iter().any(|p| p == "Pack is not available here."), "{printed:?}");
    assert!(printed.iter().any(|p| p == "GIS import is not available here."), "{printed:?}");
}

#[test]
fn a_host_with_the_dialog_says_nothing() {
    let log = Rc::new(RefCell::new(Log { etransmit: true, gis: true, ..Log::default() }));
    let mut e = engine(&log);
    e.text("ETRANSMIT");
    e.text("GISIMPORT");
    let printed = log.borrow().printed.clone();
    assert!(!printed.iter().any(|p| p.contains("not available")), "{printed:?}");
}
