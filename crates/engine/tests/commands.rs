//! The command-line cases of the 0.5 `bin/test-cadcraft.mjs` (sections "Command line", "TRIM and EXTEND", "Selection
//! options", "ZOOM Previous / Scale / Center", "Tangent object snap, deferred", "Tangent circles", the TRIM of
//! construction lines and typed points in a UCS) for the commands ported to cc-engine, driven the same way: a stub
//! host, typed lines, clicks and windows. Parts that need commands not ported yet (FILLET, EXPLODE, SELECT, NAMEDVIEW,
//! XLINE, UCS) are left out or replaced by a document loaded with the same objects.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::f64::consts::{PI, SQRT_2};
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::geom::{Bounds, prim_point, prims};
use cc_cad_geom::pick::{Circ, dist_to_entity, in_window};
use cc_engine::prompt::Kind;
use cc_engine::tancircle::{Curve, circle_ttr, circle_ttt};
use cc_engine::{Engine, Host, Lang, Pick, Tan};
use cc_geom::P2;
use serde_json::json;

#[derive(Default)]
struct Log {
    printed: Vec<String>,
    last_prompt: String,
    cursor: Option<P2>,
    shift: bool,
    selection: Vec<u64>,
    calls: Vec<String>,
    prev_calls: u32,
    view: Option<(f64, f64, f64, f64)>,
    ls_dialog: bool,
    ls_called: Option<Option<String>>,
    ps_dialog: bool,
    ps_called: u32,
    pl_dialog: bool,
    pl_current: Option<String>,
    pl_result: Option<String>,
    /// every object under a point (selection cycling), and whether cycling is on
    under: Vec<u64>,
    cycling: bool,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().printed.push(s.into());
    }
    fn prompt(&mut self, s: &str) {
        self.0.borrow_mut().last_prompt = s.into();
    }
    fn cursor(&self) -> Option<P2> {
        self.0.borrow().cursor
    }
    fn shift(&self) -> bool {
        self.0.borrow().shift
    }
    fn selection(&self) -> Vec<u64> {
        self.0.borrow().selection.clone()
    }
    fn set_selection(&mut self, ids: &[u64]) {
        self.0.borrow_mut().selection = ids.to_vec();
    }
    fn pick_at(&self, doc: &Doc, p: P2) -> Option<u64> {
        let mut best = None;
        let mut bd = 0.5;
        for e in doc.entities() {
            let d = dist_to_entity(e, p, Some(&doc.blocks));
            if d < bd {
                bd = d;
                best = e.id;
            }
        }
        best
    }
    fn pick_window(&self, doc: &Doc, w: &Bounds, crossing: bool) -> Vec<u64> {
        doc.entities().filter(|e| in_window(e, w, crossing, Some(&doc.blocks))).filter_map(|e| e.id).collect()
    }
    fn preview(&mut self, _ents: Vec<Entity>) {}
    fn zoom_extents(&mut self) {
        self.0.borrow_mut().calls.push("extents".into());
    }
    fn zoom_window(&mut self, a: P2, b: P2, exact: bool) {
        let mut l = self.0.borrow_mut();
        l.calls.push(format!("win {} {} {} {} {exact}", a.x, a.y, b.x, b.y));
        l.view = Some(((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (b.x - a.x).abs(), (b.y - a.y).abs()));
    }
    fn zoom_previous(&mut self) -> bool {
        let mut l = self.0.borrow_mut();
        l.calls.push("prev".into());
        l.prev_calls += 1;
        l.prev_calls < 2
    }
    fn zoom_by(&mut self, f: f64) {
        self.0.borrow_mut().calls.push(format!("by {f}"));
    }
    fn view_rect(&self) -> Option<(f64, f64)> {
        self.0.borrow().view.map(|v| (v.2, v.3))
    }
    fn pick_all(&self, doc: &Doc, p: P2) -> Vec<u64> {
        let u = self.0.borrow().under.clone();
        if u.is_empty() { Stub::pick_at(self, doc, p).into_iter().collect() } else { u }
    }
    fn selection_cycling(&self) -> bool {
        self.0.borrow().cycling
    }
    fn layer_states(&mut self, focus: Option<String>) -> bool {
        let mut l = self.0.borrow_mut();
        l.ls_called = Some(focus);
        l.ls_dialog
    }
    fn page_setup(&mut self) -> bool {
        let mut l = self.0.borrow_mut();
        l.ps_called = l.ps_called.saturating_add(1);
        l.ps_dialog
    }
    fn plot_styles(&mut self, current: &str) -> Pick<Option<String>> {
        let mut l = self.0.borrow_mut();
        l.pl_current = Some(current.to_string());
        if !l.pl_dialog {
            return Pick::Unsupported;
        }
        Pick::Now(l.pl_result.clone())
    }
}

/// The few catalog strings the checks read (copied from the 0.5 lang/en.json).
fn lang() -> Lang {
    Lang::new(&json!({
        "cmd.echo": "Command: {name}",
        "cmd.unknown": "Unknown command \"{name}\". Type HELP for the list.",
        "layerfilter.edit": "Layer filters: make, change or delete a filter",
        "layerfilter.name": "Filter name",
        "layerfilter.pattern": "Layer names",
        "layerfilter.color": "Color",
        "layerfilter.linetype": "Linetype",
        "layerfilter.on": "On",
        "layerfilter.frozen": "Frozen",
        "layerfilter.locked": "Locked",
        "layerfilter.plot": "Plot",
        "layerfilter.save": "Save filter",
        "layerfilter.delete": "Delete filter",
        "layerfilter.pick": "Layer filter",
        "layerfilter.yes": "Yes",
        "layerfilter.no": "No",
        "layerfilter.saved": "Layer filter {name} saved: {n} layers match now.",
        "layerfilter.deleted": "Layer filter {name} deleted.",
        "layerfilter.err.name": "Give the filter a name.",
        "layerfilter.count": "{n} of {total} layers match",
        "layerstate.none": "No layer states saved yet.",
        "layerstate.line.option": "Layer state option",
        "layerstate.line.name": "Layer state name or ? to list",
        "layerstate.line.desc": "Note for the state (Enter for none)",
        "layerstate.line.which": "Properties to restore [All / Choose]",
        "layerstate.line.off": "Turn off layers that are not in the state? [Yes / No]",
        "layerstate.saved": "Layer state {name} saved ({n} layers).",
        "layerstate.replaced": "Layer state {name} replaced ({n} layers).",
        "layerstate.restored": "Layer state {name} restored: {n} layers read, {changed} changed.",
        "layerstate.item": "{n} layers, {frozen} frozen, {locked} locked",
        "layerstate.line.newname": "New name",
        "layerstate.err.missing": "There is no layer state named {name}.",
        "layerstate.deleted": "Layer state {name} deleted.",
        "type.line": "Line",
        "xd.added": "Added the items to {n} objects under {app}.",
        "xd.app": "Application {app}: {n} items, {bytes} bytes",
        "xd.app.own": "Application {app} (CadCraft's own, read only): {n} items, {bytes} bytes",
        "xd.app.prompt": "Application name",
        "xd.ask.handle": "Handle of an object (hex)",
        "xd.ask.int": "Integer (-32768 to 32767)",
        "xd.ask.layer": "Layer name",
        "xd.ask.long": "Long integer",
        "xd.ask.point": "Point",
        "xd.ask.real": "Real number",
        "xd.ask.string": "Text",
        "xd.bad.handle": "No object has the handle {handle}.",
        "xd.bad.layer": "There is no layer named {name}.",
        "xd.bad.value": "That is not a valid {kind}.",
        "xd.edit.brace": "A control brace has no value to change. Remove it or replace the list.",
        "xd.edit.which": "Item number to change",
        "xd.edited": "Changed item {item} of {app} on {n} objects.",
        "xd.err.braces": "The control braces do not match. Every Begin needs an End.",
        "xd.err.item": "Item {n} is not a valid extended data item.",
        "xd.err.many": "There are too many registered applications.",
        "xd.err.name": "That is not a usable application name (1 to 31 characters, none of < > / \\ \" : ; ? * | , = `).",
        "xd.err.readonly": "{app} belongs to the program and cannot be changed.",
        "xd.err.room": "Over the limit by {over} bytes (an object holds at most {limit} bytes of extended data). Nothing changed.",
        "xd.help": "Add, replace, change or remove an application's extended data on the selected objects. Items are text, reals, integers, points, layer names, handles and control braces.",
        "xd.item": "  {n}. {code} {kind}: {text}",
        "xd.item.prompt": "Item {n}",
        "xd.kind.brace": "control brace",
        "xd.kind.handle": "handle",
        "xd.kind.integer": "integer",
        "xd.kind.layer": "layer name",
        "xd.kind.long": "long integer",
        "xd.kind.point": "point",
        "xd.kind.real": "real",
        "xd.kind.string": "text",
        "xd.kind.unknown": "other",
        "xd.list.help": "List the extended data of the selected objects, by application name.",
        "xd.locked": "None of the selected objects can be changed (locked layers).",
        "xd.noapp": "The first object has no data under {app}.",
        "xd.none": "No extended data on the {n} selected objects.",
        "xd.nothing": "No items given. Nothing changed.",
        "xd.o.add": "Add",
        "xd.o.begin": "Begin",
        "xd.o.done": "Done",
        "xd.o.edit": "Edit",
        "xd.o.end": "End",
        "xd.o.handle": "Handle",
        "xd.o.integer": "Integer",
        "xd.o.layer": "lAyer",
        "xd.o.list": "List",
        "xd.o.long": "Long",
        "xd.o.point": "Point",
        "xd.o.real": "Real",
        "xd.o.remove": "Remove",
        "xd.o.replace": "Replace",
        "xd.o.string": "String",
        "xd.object": "{type} {id}: {room} bytes of extended data still free",
        "xd.option": "Extended data option",
        "xd.regapp.added": "Registered application {app}.",
        "xd.regapp.had": "Application {app} is already registered.",
        "xd.regapp.help": "Register an application name so extended data can be attached under it. Enter alone lists the registered names.",
        "xd.regapp.list": "{n} registered applications: {list}",
        "xd.regapp.prompt": "Application name to register (Enter lists them)",
        "xd.remove.which": "Item number to remove (0 removes all of the application's data)",
        "xd.removed": "Removed {app} from {n} objects.",
        "xd.removed.item": "Removed item {item} of {app} on {n} objects.",
        "xd.replaced": "Replaced the data under {app} on {n} objects.",
        "xd.select": "Select objects",
        "cmd.trim.pick": "Select object to trim or shift-select to extend",
        "cmd.dimedit.done": "{n} dimensions changed.",
        "cmd.dimedit.home": "Home",
        "cmd.dimedit.rotate.angle": "Angle of the dimension text (0 puts it back)",
        "cmd.dimtedit.angle": "Angle",
        "cmd.dimtedit.center": "Center",
        "cmd.dimtedit.left": "Left",
        "cmd.dimtedit.linear.only": "{n} dimensions are not linear or aligned: their text stays where the style puts it.",
        "cmd.dimtedit.option": "Dimension text [Left/Right/Center/Home/Angle]",
        "cmd.dimtedit.right": "Right",
        "cmd.dimtedit.select": "Select a dimension",
        "dimx.assoc.c": "Specify the vertex on an object (Enter keeps it)",
        "dimx.assoc.curve": "Select arc or circle (Enter skips this dimension)",
        "dimx.assoc.curve.only": "Pick an arc or a circle.",
        "dimx.assoc.done": "Tied {n} dimension points to objects. They follow when the objects move.",
        "dimx.assoc.freed": "Freed {n} dimensions from their objects ({skipped} were not tied).",
        "dimx.assoc.nohost": "No object has an end, a middle, a corner or a center there. Snap to one.",
        "dimx.assoc.p1": "Specify first extension line origin on an object (Enter keeps it)",
        "dimx.assoc.p2": "Specify second extension line origin on an object (Enter keeps it)",
        "dimx.assoc.select": "Select dimensions",
        "dimx.need.dims": "No dimensions selected.",
        "dimx.text": "Dimension text = {v}",
        "dimx.jog.pick": "Select arc or circle",
        "dimx.jog.only": "Pick an arc, a circle or the arc segment of a polyline.",
        "dimx.jog.override": "Specify center location override",
        "dimx.jog.loc": "Specify jog location",
        "dimx.break.select": "Select dimensions to add or remove breaks",
        "dimx.break.mode": "Break where other objects cross",
        "dimx.break.manual.one": "Manual breaks work on one dimension at a time. Select one dimension.",
        "dimx.break.first": "Specify first break point",
        "dimx.break.second": "Specify second break point",
        "dimx.break.manual.none": "The two points are at the same place on the dimension.",
        "dimx.break.done": "Added {n} breaks to {d} dimensions.",
        "dimx.break.removed": "Removed the breaks from {n} dimensions.",
        "dimx.space.base": "Select base dimension",
        "dimx.space.only": "Pick a linear, aligned, angular or arc length dimension.",
        "dimx.space.select": "Select dimensions to space",
        "dimx.space.value": "Enter spacing value or Auto",
        "dimx.space.bad": "That is not a spacing. Type a distance (0 lines them up) or Auto.",
        "dimx.space.none": "None of those dimensions is parallel to the base dimension.",
        "dimx.space.done": "Spaced {n} dimensions.",
        "opt.auto": "Auto",
        "opt.manual": "Manual",
        "opt.remove": "Remove",
        "opt.cuttingedges": "cuTting edges",
        "cmd.trim.done": { "one": "Trimmed {n} object.", "other": "Trimmed {n} objects." },
        "cmd.trim.settings": "Current settings: {mode} mode, edges: {edge}",
        "opt.quick": "Quick",
        "opt.noextend": "No extend",
        "opt.extend": "Extend",
        "opt.standard": "Standard",
        "cmd.trim.erased": { "one": "Nothing crossed {n} object, so it was erased (Quick mode; mOde, Standard keeps such objects).", "other": "Nothing crossed {n} objects, so they were erased (Quick mode; mOde, Standard keeps such objects)." },
        "cmd.trim.edges.n": { "one": "{n} edge chosen.", "other": "{n} edges chosen." },
        "cmd.trim.nothing": "Nothing to trim there: no chosen edge crosses that object.",
        "cmd.extend.pick": "Select object to extend or shift-select to trim",
        "sel.help": "Click objects or drag a window, then press Enter.",
        "sel.remove.prompt": "Remove objects",
        "sel.removed": { "one": "{n} removed", "other": "{n} removed" },
        "sel.previous.none": "There is no previous selection yet.",
        "cmd.zoom.noprev": "There is no previous view yet.",
        "pagesetup.absent": "Page setups are not available here.",
        "plotstyle.cmd.browser": "The plot style table editor opens in the app's page.",
        "plotstyle.cmd.done": "Plot style tables closed. Choose one for a sheet in the Plot dialog.",
        "cmd.circle.no_circle": "Circle does not exist.",
        "cmd.sim.select": "Select objects",
        "opt.undo": "Undo",
        "opt.close": "Close",
        "sel.opt.fence": "Fence",
        "sel.opt.crossing": "Crossing",
        "sel.opt.window": "Window",
        "sel.opt.previous": "Previous",
        "sel.opt.remove": "Remove",
        "sel.opt.add": "Add",
        "blockparams.ask.ashow": "These objects are in this state [Show/Hide/Free]",
        "blockparams.ask.block": "Block name",
        "blockparams.ask.pdel": "[Edit/Remove]",
        "blockparams.ask.pexpr": "Value or formula (a number, or an expression over other parameters)",
        "blockparams.ask.pkind": "Type [Number/Length/Angle/Count/Yes/no]",
        "blockparams.ask.pname": "Parameter name (a new name adds one, a known one edits it)",
        "blockparams.ask.rname": "Parameter or visibility parameter of this reference",
        "blockparams.ask.sact": "[New/Rename/Remove/When]",
        "blockparams.ask.select": "Select objects of the block",
        "blockparams.ask.sname": "State name",
        "blockparams.ask.swhen": "The formula's result that shows this state (empty = by its place in the list)",
        "blockparams.ask.vact": "[Formula/Rename/Remove]",
        "blockparams.ask.vexpr": "Formula that picks the state (empty = the reference chooses)",
        "blockparams.ask.vname": "Visibility parameter name",
        "blockparams.ask.what": "[Parameter/Visibility/State/Assign/Reference/Done]",
        "blockparams.err.count": "A count is a whole number from 0.",
        "blockparams.err.dupstate": "A state with that name exists.",
        "blockparams.err.dupvis": "A visibility parameter with that name exists.",
        "blockparams.err.dyn": "That is not something a parametric block holds.",
        "blockparams.err.dyn.acts": "The action was not kept: a formula in it does not read, or names something that is not a parameter of this block.",
        "blockparams.err.dyn.grips": "The grip was not kept: it must name a parameter of this block, and its place must be two formulas.",
        "blockparams.err.dyn.tables": "The size table was not kept: every column must be a parameter of this block and every row needs a name and a value for each column.",
        "blockparams.err.kind": "Unknown type.",
        "blockparams.err.laststate": "The last state stays.",
        "blockparams.err.limit": "That is the most this block can hold.",
        "blockparams.err.long": "That formula is too long.",
        "blockparams.err.name": "Give it a name.",
        "blockparams.err.noparam": "There is no such parameter.",
        "blockparams.err.nostate": "The formula gave {v}, which is no state; the default shows.",
        "blockparams.err.nostate0": "There is no such state.",
        "blockparams.err.notable": "There is no such size table or row.",
        "blockparams.err.novalue": "The formula uses {v}, which has no value.",
        "blockparams.err.novis": "There is no such visibility parameter.",
        "blockparams.err.range": "That value is out of range.",
        "blockparams.err.set.list": "This parameter takes only these values: {v}.",
        "blockparams.err.set.max": "That is above what this parameter takes ({v}).",
        "blockparams.err.set.min": "That is below what this parameter takes ({v}).",
        "blockparams.err.set.step": "That is not one of the steps this parameter takes ({v}).",
        "blockparams.err.usedby": "Used by the formula of {list}.",
        "blockparams.err.usedbydyn": "An action, a grip or a size table of this block works with it. Remove those first (PBLOCK, Remove).",
        "blockparams.err.when": "That is not a number.",
        "blockparams.err.yesno": "Yes/no is 0 or 1.",
        "blockparams.help": "Block parameters: named parameters with formulas, and several visibility parameters in one block. Works in the block editor (assign the selected objects to a state) and on a selected reference (its own values and states).",
        "blockparams.kind.angle": "angle",
        "blockparams.kind.count": "count",
        "blockparams.kind.length": "length",
        "blockparams.kind.number": "number",
        "blockparams.kind.yesno": "yes/no",
        "blockparams.say.assigned": "{n} objects: {vis} / {state}.",
        "blockparams.say.dyn": "{name} came from a DWG with its own dynamic data and keeps its one visibility parameter (BVSTATE).",
        "blockparams.say.error": "Not done: {why}",
        "blockparams.say.head": "Parameters of block {name}:",
        "blockparams.say.neededitor": "Open the block in the block editor (BEDIT) to put objects under a state.",
        "blockparams.say.needref": "Select a reference of the block first (outside the block editor).",
        "blockparams.say.noblock": "There is no block called {name}.",
        "blockparams.say.novis": "There is no visibility parameter or parameter called {name}.",
        "blockparams.say.param": "{name} = {expr}  ({kind}) → {value}",
        "blockparams.say.vis": "Visibility {name}: shows {now} of {list}; {n} objects; formula {expr}",
        "pb.ask.angle": "Angle in degrees (a formula)",
        "pb.ask.centre": "Centre point",
        "pb.ask.count": "How many in all (a formula)",
        "pb.ask.cx": "Centre the angle is measured about, X (a formula)",
        "pb.ask.cy": "Centre the angle is measured about, Y (a formula)",
        "pb.ask.dir": "Dragging which way makes the value larger",
        "pb.ask.dx": "Distance along X (a formula, for example Width - 900)",
        "pb.ask.dy": "Distance along Y (a formula)",
        "pb.ask.factor": "Scale factor (a formula)",
        "pb.ask.frame1": "First corner of the stretch frame (points inside it move)",
        "pb.ask.frame2": "Opposite corner",
        "pb.ask.gpoint": "Pick the grip's place",
        "pb.ask.griptype": "Grip type",
        "pb.ask.gwhere": "Where the grip sits",
        "pb.ask.gx": "Where the grip sits, X (a formula)",
        "pb.ask.gy": "Where the grip sits, Y (a formula)",
        "pb.ask.listof": "List of what (a parameter with a list of values, a size table or a visibility parameter)",
        "pb.ask.mirror1": "First point of the mirror line",
        "pb.ask.mirror2": "Second point of the mirror line",
        "pb.ask.mult": "Change per unit dragged (a number or a formula; 2 for a size measured both ways from the middle)",
        "pb.ask.number": "Its number in the list above",
        "pb.ask.objects": "Select the objects it is for (Enter: every object)",
        "pb.ask.remove": "Remove what",
        "pb.ask.step": "Angle between them in degrees (a formula)",
        "pb.ask.tcols": "The parameters it sets (names with commas between)",
        "pb.ask.tname": "Size table name",
        "pb.ask.trow": "A row as: name = value, value (Enter when done)",
        "pb.ask.values": "Values this parameter takes (Enter keeps them; a dash for any value)",
        "pb.ask.what": "What to add",
        "pb.ask.when": "Mirror when this is not 0 (a yes/no parameter or a formula)",
        "pb.bpm.acts": "Actions, in the order they run",
        "pb.bpm.col.set": "Values it takes",
        "pb.bpm.grips": "Grips",
        "pb.bpm.how": "Add actions, grips and size tables with the PBLOCK command.",
        "pb.bpm.none": "Nothing yet: this block's parameters do not change its shape.",
        "pb.bpm.remove": "Remove",
        "pb.bpm.set.empty": "any",
        "pb.bpm.set.of": "Values {name} takes",
        "pb.bpm.tables": "Size tables",
        "pb.bpm.title": "What the parameters do",
        "pb.err.value": "That value was not taken: {why}",
        "pb.export.ask.category": "Library category (for example furniture/tables, openings/doors, symbols/annotation)",
        "pb.export.ask.description": "A sentence about it (Enter for none)",
        "pb.export.ask.ifc": "IFC class (what other software reads it as: IfcAnnotation for a drawing-only symbol)",
        "pb.export.ask.kind": "Kind ({list})",
        "pb.export.ask.name": "Name of the Library item",
        "pb.export.badcategory": "That is not a Library category.",
        "pb.export.badifc": "The IFC class must be a name such as IfcFurniture or IfcAnnotation.",
        "pb.export.badkind": "The kind must be one of: {list}.",
        "pb.export.done": "Wrote {file}. Open it from Library › Files to place it, keep it or send it to the Library.",
        "pb.export.done.skipped": "Wrote {file}. {n} objects of kinds a Library item does not hold were left out. Open it from Library › Files.",
        "pb.export.editor": "Save or discard the block editor first.",
        "pb.export.help": "PBEXPORT: save a block and its parameters as a Library item file.",
        "pb.export.nohost": "This build cannot save a file from here.",
        "pb.export.plain": "{name} has no parameters. Add them with BPARAMS and PBLOCK first.",
        "pb.export.problems": "The item was not written: {why}",
        "pb.export.units": "Set this drawing's units to millimetres first: a Library item is in millimetres.",
        "pb.export.widths": "{n} polylines had widths: a Library item draws them as thin lines.",
        "pb.grip.nolist": "{name}: there is nothing to choose from.",
        "pb.help": "PBLOCK: say what a block's parameters do. Add actions (stretch, move, rotate, scale, mirror, array, polar array), grips, size tables and the values a parameter takes. Make the parameters first with BPARAMS.",
        "pb.opt.action": "Action",
        "pb.opt.down": "Down",
        "pb.opt.flip": "Flip",
        "pb.opt.grip": "Grip",
        "pb.opt.mirror": "mIrror",
        "pb.opt.move": "Move",
        "pb.opt.stretch": "Stretch",
        "pb.opt.type": "Type",
        "pb.opt.up": "Up",
        "pb.opt.values": "Values",
        "pb.props.custom": "Custom",
        "pb.props.is": "Parametric: its values are under Custom",
        "pb.props.table.title": "A size table of this block: choosing a row sets several of its values at once.",
        "pb.props.value.title": "A value of this block. Type a number or a formula; the block is drawn again from it.",
        "pb.props.worked": "{name} (worked out)",
        "pb.say.act": "Action {i}: {what}",
        "pb.say.blockcoords": "No reference of this block is selected, so points are taken in the block's own coordinates. Select a reference first (or open the block editor) to pick points on what you see.",
        "pb.say.done": "Done.",
        "pb.say.grip": "Grip {i}: {what}",
        "pb.say.head": "Parametric block {name}. Parameters: {params}",
        "pb.say.noparams": "This block has no parameters yet. Add them with BPARAMS, then come back.",
        "pb.say.placed": "This block has parameters. Select it and drag its grips, or change its values in Properties › Custom.",
        "pb.say.table": "Size table {what}",
        "pb.say.trow": "Write a row as: name = value, value",
        "pb.say.values": "Write the values as 300..2400, 300..2400 step 50, or a list such as 6, 8, 10. Empty takes any value.",
        "pb.undo.value": "Block value",
    }))
}

struct H {
    eng: Engine,
    log: Rc<RefCell<Log>>,
}

impl H {
    fn new() -> H {
        H::with(Doc::new())
    }
    fn load(v: serde_json::Value) -> H {
        let mut d = Doc::new();
        d.load(&v);
        H::with(d)
    }
    fn with(doc: Doc) -> H {
        let log = Rc::new(RefCell::new(Log { cursor: Some(P2::new(0.0, 0.0)), ..Log::default() }));
        let eng = Engine::new(doc, Box::new(Stub(Rc::clone(&log))), lang());
        H { eng, log }
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    fn click(&mut self, x: f64, y: f64) -> bool {
        self.eng.click(P2::new(x, y), None, P2::new(x, y))
    }
    fn count(&self) -> usize {
        self.eng.doc().count()
    }
    fn all(&self) -> Vec<Entity> {
        self.eng.doc().all()
    }
    fn printed(&self) -> Vec<String> {
        self.log.borrow().printed.clone()
    }
    fn said(&self, s: &str) -> bool {
        self.log.borrow().printed.iter().any(|p| p == s)
    }
    fn prompt(&self) -> String {
        self.log.borrow().last_prompt.clone()
    }
    fn sel(&self) -> Vec<u64> {
        self.log.borrow().selection.clone()
    }
    fn set_sel(&self, ids: &[u64]) {
        self.log.borrow_mut().selection = ids.to_vec();
    }
    fn undo_depth(&self) -> usize {
        self.eng.doc().undo_stack.len()
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}
fn ln(e: &Entity) -> Option<(f64, f64, f64, f64)> {
    if let Geo::Line(l) = &e.geo { Some((l.x1, l.y1, l.x2, l.y2)) } else { None }
}
fn lines(h: &H) -> Vec<(f64, f64, f64, f64)> {
    h.all().iter().filter_map(ln).collect()
}
fn circles(h: &H) -> Vec<(f64, f64, f64)> {
    h.all().iter().filter_map(|e| if let Geo::Circle(c) = &e.geo { Some((c.cx, c.cy, c.r)) } else { None }).collect()
}
/// An object's stored extended data (`e.xd`) as the drawing keeps it.
fn xd_of(h: &H, id: u64) -> Option<serde_json::Value> {
    h.eng.doc().get(id).and_then(|e| e.extra.get("xd").cloned())
}

// ---------------------------------------------------------------------------------------------------- Command line

#[test]
fn line_with_relative_polar_and_close_is_one_undo_step() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "@10,0", "@0,10", "@10<180", "C"]);
    let l = lines(&h);
    assert_eq!(l.len(), 4, "LINE with relative, polar and Close → 4 lines");
    assert!(near(l[2].2, 0.0) && near(l[2].3, 10.0) && near(l[3].2, 0.0) && near(l[3].3, 0.0), "polar @10<180 and Close land right");
    assert_eq!(h.undo_depth(), 1, "the whole LINE command is one undo step");
    h.eng.doc_mut().undo();
    assert_eq!(h.count(), 0, "undo removes all four");
    h.eng.doc_mut().redo();
    assert_eq!(h.count(), 4, "redo brings them back");
    assert!(h.said("Command: LINE"), "command echoed in the history");
}

#[test]
fn line_undo_option_enter_repeats_and_direct_distance() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "5,0", "5,5", "U", ""]);
    assert_eq!(h.count(), 1, "LINE Undo option removes the last segment");
    h.ty(&[""]);
    assert_eq!(h.eng.running(), Some("LINE"), "Enter at an empty prompt repeats the last command");
    h.log.borrow_mut().cursor = Some(P2::new(100.0, 0.0));
    h.ty(&["0,0", "25", ""]);
    let last = *lines(&h).last().unwrap();
    assert!(near(last.2, 25.0) && near(last.3, 0.0), "direct distance entry follows the cursor direction: {last:?}");
}

#[test]
fn draw_commands() {
    let mut h = H::new();
    h.ty(&["C", "0,0", "5"]);
    h.ty(&["CIRCLE", "2P", "0,0", "10,0"]);
    h.ty(&["C", "3P", "0,5", "5,0", "0,-5"]);
    let cs = circles(&h);
    assert!(
        cs.len() == 3 && near(cs[0].2, 5.0) && near(cs[1].2, 5.0) && near(cs[1].0, 5.0) && near(cs[2].2, 5.0) && near(cs[2].0, 0.0),
        "CIRCLE radius, 2P, 3P"
    );
    h.ty(&["A", "5,0", "0,5", "-5,0"]);
    let a = h.all().pop().unwrap();
    let mid = prim_point(&prims(&a, None)[0], 0.5);
    assert!(matches!(&a.geo, Geo::Arc(x) if near(x.r, 5.0)) && near(mid.y, 5.0), "ARC 3 points");
    h.ty(&["REC", "0,0", "@20,10"]);
    let r = h.all().pop().unwrap();
    assert!(
        matches!(&r.geo, Geo::Poly(p) if p.is_closed() && p.pts.len() == 4 && near(p.pts[2].x, 20.0) && near(p.pts[2].y, 10.0)),
        "RECTANG"
    );
    h.ty(&["POL", "6", "0,0", "I", "10,0"]);
    let p = h.all().pop().unwrap();
    assert!(matches!(&p.geo, Geo::Poly(p) if p.pts.len() == 6 && near(p.pts[0].x, 10.0) && near(p.pts[0].y, 0.0)), "POLYGON inscribed");
    h.ty(&["PL", "0,0", "10,0", "A", "10,10", "L", "0,10", "C"]);
    let pl = h.all().pop().unwrap();
    assert!(
        matches!(&pl.geo, Geo::Poly(p) if p.is_closed() && p.pts.len() == 4 && (p.pts[1].bulge() - 1.0).abs() < 1e-9),
        "PLINE with a tangent arc segment (half circle, bulge 1): {:?}",
        pl.to_value()
    );
    h.ty(&["EL", "-10,0", "10,0", "5"]);
    let el = h.all().pop().unwrap();
    assert!(matches!(&el.geo, Geo::Ellipse(e) if near(e.ratio, 0.5)), "ELLIPSE");
    h.ty(&["DT", "0,0", "2.5", "0", "Hello, world", "Second line", ""]);
    let all = h.all();
    let tx: Vec<_> = all.iter().rev().take(2).collect();
    match (&tx[1].geo, &tx[0].geo) {
        (Geo::Text(a), Geo::Text(b)) => {
            assert!(a.s == "Hello, world" && b.s == "Second line" && b.y < 0.0, "TEXT keeps spaces and commas; Enter starts the next line")
        }
        _ => panic!("two texts expected"),
    }
    assert!(!h.eng.busy(), "empty line ends TEXT");
}

#[test]
fn trim_move_copy_and_erase_by_window() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "30,0", ""]);
    h.ty(&["L", "10,-5", "10,5", ""]);
    h.ty(&["L", "20,-5", "20,5", ""]);
    h.ty(&["TR"]);
    h.click(15.0, 0.0);
    h.ty(&[""]);
    assert!(h.count() == 4 && lines(&h).iter().filter(|l| l.1 == 0.0 && l.3 == 0.0).count() == 2, "TRIM removes the middle of the line");
    assert_eq!(h.eng.doc().undo_stack.last().map(|s| s.label.clone()), Some("TRIM".into()), "TRIM is one undo step");
    h.eng.doc_mut().undo();
    assert_eq!(h.count(), 3, "undo TRIM restores the line");

    let long = h.all().into_iter().find(|e| ln(e).is_some_and(|l| l.0 == 0.0 && l.2 == 30.0)).and_then(|e| e.id).unwrap();
    h.set_sel(&[long]);
    h.ty(&["M", "0,0", "0,100"]);
    let l = ln(h.eng.doc().get(long).unwrap()).unwrap();
    assert!(near(l.1, 100.0) && near(l.2, 30.0), "MOVE on a preselected object (noun-verb)");
    h.set_sel(&[]);
    h.ty(&["CO"]);
    h.click(10.0, 0.0);
    h.ty(&["", "10,0", "@5,0", "@10,0", ""]);
    assert_eq!(h.count(), 5, "COPY multiple");
    h.ty(&["E"]);
    assert!(h.sel().is_empty(), "a finished command clears the selection");
    h.eng.window(Bounds { min_x: 14.0, min_y: -6.0, max_x: 26.0, max_y: 6.0 }, false);
    h.ty(&[""]);
    assert!(h.count() == 2 && lines(&h).iter().all(|l| l.0 != 15.0 && l.0 != 20.0 && l.0 != 25.0), "ERASE by window");
}

#[test]
fn rotate_scale_mirror_offset_and_invalid_input() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "10,0", ""]);
    let id = h.all()[0].id.unwrap();
    h.set_sel(&[id]);
    h.ty(&["RO", "0,0", "90"]);
    let l = lines(&h)[0];
    assert!(near(l.2, 0.0) && near(l.3, 10.0), "ROTATE 90");
    h.set_sel(&[id]);
    h.ty(&["SC", "0,0", "2"]);
    assert!(near(lines(&h)[0].3, 20.0), "SCALE 2");
    h.set_sel(&[id]);
    h.ty(&["MI", "5,0", "5,1", ""]);
    assert!(h.count() == 2 && near(lines(&h)[1].0, 10.0), "MIRROR keeps the source by default");
    h.ty(&["O", "3"]);
    h.click(0.0, 10.0);
    h.ty(&["2,10", ""]);
    assert!(h.count() == 3 && near(lines(&h)[2].0, 3.0), "OFFSET 3 to the picked side");
    h.ty(&["L", "0,0", "1,1"]);
    let before = h.count();
    h.ty(&["xyz"]);
    assert_eq!(h.count(), before, "invalid point input is refused, the command keeps waiting");
    assert_eq!(h.eng.expects(), Some(Kind::Point));
}

#[test]
fn unknown_command_and_esc() {
    let mut h = H::new();
    h.ty(&["NOSUCH"]);
    assert!(h.printed().iter().any(|l| l.contains("Unknown command")), "unknown command reported");
    h.ty(&["C", "0,0"]);
    h.eng.escape();
    assert!(!h.eng.busy() && h.said("*Cancel*"), "Esc cancels");
}

// ---------------------------------------------------------------------------------------------------- TRIM and EXTEND

fn comb(h: &mut H) {
    h.ty(&["L", "-5,0", "100,0", ""]);
    for i in 0..20 {
        let x = i * 5;
        h.ty(&["L", &format!("{x},-10"), &format!("{x},10"), ""]);
    }
}
fn uprights(h: &H) -> Vec<(f64, f64, f64, f64)> {
    lines(h).into_iter().filter(|l| l.0 == l.2).collect()
}
fn ghost_line(e: &Entity) -> Option<(f64, f64, f64, f64)> {
    (e.extra.get("ghost") == Some(&json!(true))).then(|| ln(e)).flatten()
}

#[test]
fn trim_by_drag_fence_preview_and_two_clicks() {
    let mut h = H::new();
    comb(&mut h);
    h.ty(&["TR"]);
    assert!(
        h.prompt().starts_with("Select object to trim or shift-select to extend") && h.prompt().contains("cuTting edges"),
        "TRIM asks for a piece, with its options: {}",
        h.prompt()
    );
    let steps0 = h.undo_depth();
    h.eng.path(&[P2::new(-2.0, 5.0), P2::new(40.0, 6.0), P2::new(98.0, 5.0)]);
    let ups = uprights(&h);
    assert!(
        ups.len() == 20 && ups.iter().all(|e| near(e.1.max(e.3), 0.0)) && h.count() == 21,
        "a dragged path trims all 20 top pieces back to the line"
    );
    assert!(h.undo_depth() == steps0 + 1 && h.said("Trimmed 20 objects."), "the whole path is one undo step, and says how many");
    h.ty(&["U"]);
    assert!(uprights(&h).iter().all(|e| near(e.1.max(e.3), 10.0)), "Undo inside TRIM puts all 20 back at once");
    h.ty(&["F", "-2,-5", "98,-5", ""]);
    assert!(
        uprights(&h).iter().all(|e| near(e.1.min(e.3), 0.0) && near(e.1.max(e.3), 10.0)),
        "F (fence) trims every bottom piece the fence crosses"
    );
    h.ty(&["U"]);
    let g1 = h.eng.preview(P2::new(2.5, 0.0));
    let g = g1.first().and_then(ghost_line);
    assert!(
        g1.len() == 1 && g.is_some_and(|g| near(g.0.min(g.2), 0.0) && near(g.0.max(g.2), 5.0)),
        "hover preview: the piece between two uprights, marked ghost"
    );
    h.eng.set_drag_path(Some(vec![P2::new(-2.0, 5.0), P2::new(22.0, 5.0)]));
    let g2 = h.eng.preview(P2::new(22.0, 5.0));
    h.eng.set_drag_path(None);
    assert!(
        g2.len() == 5 && g2.iter().all(|e| ghost_line(e).is_some_and(|l| near(l.1.min(l.3), 0.0) && near(l.1.max(l.3), 10.0))),
        "drag preview: the five top pieces the path has crossed so far ({})",
        g2.len()
    );
    assert!(h.eng.preview(P2::new(300.0, 300.0)).is_empty(), "no preview over empty space");
    h.click(-3.0, -6.0);
    h.click(12.0, -6.0);
    assert_eq!(
        uprights(&h).iter().filter(|e| near(e.1.min(e.3), 0.0)).count(),
        3,
        "two clicks on empty spots trim along the line between them (3 bottoms)"
    );
    h.ty(&[""]);
    assert!(!h.eng.busy(), "Enter ends TRIM");
}

#[test]
fn shift_drag_in_trim_extends_and_shift_click_in_extend_trims() {
    let mut h = H::new();
    h.ty(&["L", "10,-1", "10,10", ""]);
    for k in 1..=5 {
        h.ty(&["L", &format!("0,{k}"), &format!("5,{k}"), ""]);
    }
    h.ty(&["TR"]);
    h.log.borrow_mut().shift = true;
    let gx = h.eng.preview(P2::new(4.9, 3.0));
    let g = gx.first().and_then(ghost_line);
    assert!(
        gx.len() == 1 && g.is_some_and(|g| near(g.0.min(g.2), 5.0) && near(g.0.max(g.2), 10.0)),
        "Shift held in TRIM: the preview is the part an extend would add (5 → 10)"
    );
    h.eng.path(&[P2::new(3.0, 0.0), P2::new(3.0, 6.0)]);
    h.log.borrow_mut().shift = false;
    let runs: Vec<_> = lines(&h).into_iter().filter(|e| e.1 == e.3).collect();
    assert!(runs.len() == 5 && runs.iter().all(|e| near(e.0.max(e.2), 10.0)), "Shift+drag in TRIM extends the five lines to the boundary");
    h.ty(&[""]);
    h.ty(&["L", "-10,7", "30,7", ""]);
    h.ty(&["EX"]);
    assert!(h.prompt().starts_with("Select object to extend or shift-select to trim"), "EXTEND asks with its own wording");
    h.log.borrow_mut().shift = true;
    h.click(20.0, 7.0);
    h.log.borrow_mut().shift = false;
    let top = lines(&h).into_iter().find(|e| e.1 == 7.0 && e.3 == 7.0).unwrap();
    assert!(near(top.0.max(top.2), 10.0), "Shift+click in EXTEND trims instead");
    h.ty(&[""]);
}

#[test]
fn quick_mode_erases_what_nothing_crosses_standard_keeps_it() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "30,0", "", "L", "10,-5", "10,5", "", "L", "20,-5", "20,5", "", "L", "0,50", "10,50", ""]);
    h.ty(&["TR"]);
    assert!(h.said("Current settings: Quick mode, edges: No extend"), "TRIM says its settings (Quick, no extend)");
    h.click(5.0, 50.0);
    assert!(
        h.count() == 3 && h.said("Nothing crossed 1 object, so it was erased (Quick mode; mOde, Standard keeps such objects)."),
        "Quick mode: a line nothing crosses is erased, and says so"
    );
    h.ty(&["U", "O", "S"]);
    h.click(10.0, 3.0);
    h.ty(&[""]);
    assert!(h.said("1 edge chosen."), "mOde Standard asks for cutting edges (one chosen)");
    h.click(25.0, 0.0);
    let base: Vec<_> = lines(&h).into_iter().filter(|e| e.1 == 0.0 && e.3 == 0.0).collect();
    assert!(base.len() == 1 && near(base[0].0.max(base[0].2), 10.0), "Standard: only the chosen edge cuts, so 10 → 30 goes in one piece");
    h.click(5.0, 50.0);
    assert!(
        h.count() == 4 && h.said("Nothing to trim there: no chosen edge crosses that object."),
        "Standard: an object no edge crosses is left alone"
    );
    h.ty(&["O", "Q", ""]);
    assert!(!h.eng.state().trim_standard, "mOde Quick goes back (kept for the session)");
}

#[test]
fn crossing_edge_extend_and_erase() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "30,0", "", "L", "10,-5", "10,5", "", "L", "20,-5", "20,5", ""]);
    h.ty(&["TR", "C", "12,-1", "18,1"]);
    assert_eq!(lines(&h).iter().filter(|e| e.1 == 0.0 && e.3 == 0.0).count(), 2, "C (crossing) removes the piece inside the window");
    h.ty(&[""]);
    let mut g = H::new();
    g.ty(&["L", "0,0", "30,0", "", "L", "10,1", "10,5", ""]);
    g.ty(&["TR", "E", "E"]);
    assert!(g.said("Current settings: Quick mode, edges: Extend"), "Edge Extend is said");
    g.click(5.0, 0.0);
    let left = lines(&g).into_iter().find(|e| e.1 == 0.0 && e.3 == 0.0).unwrap();
    assert!(near(left.0.min(left.2), 10.0) && near(left.0.max(left.2), 30.0), "with Edge Extend a short line cuts where it would reach");
    g.ty(&["R"]);
    g.click(10.0, 3.0);
    g.ty(&[""]);
    assert_eq!(g.count(), 1, "eRase erases without leaving TRIM");
    assert_eq!(g.eng.running(), Some("TRIM"), "and TRIM goes on");
    g.ty(&[""]);
    g.ty(&["TR", "E", "N", ""]);
    assert_eq!(g.eng.state().edge_mode, 0);
}

#[test]
fn trim_construction_lines() {
    let mut h = H::load(json!({ "entities": [{ "type": "xline", "layer": "0", "x": 0, "y": 50, "dx": 1, "dy": 0 }] }));
    h.ty(&["L", "120,-100", "120,300", "", "L", "0,0", "200,100", ""]);
    h.ty(&["TR"]);
    h.click(170.0, 50.0);
    h.ty(&[""]);
    let all = h.all();
    let r = all.iter().find_map(|e| if let Geo::Ray(r) = &e.geo { Some(r.clone()) } else { None }).unwrap();
    assert!(
        near(r.x, 120.0) && near(r.y, 50.0) && r.dx < 0.0 && !all.iter().any(|e| matches!(e.geo, Geo::Xline(_))),
        "TRIM by a click: the right part of an xline goes, a ray from the cut is left"
    );
    h.ty(&["TR"]);
    h.click(110.0, 55.0);
    h.ty(&[""]);
    let cut = lines(&h).into_iter().find(|e| near(e.0, 0.0)).unwrap();
    assert!(near(cut.2, 100.0) && near(cut.3, 50.0), "an ordinary line is cut by the ray (a construction line is a cutting edge too)");
}

// ---------------------------------------------------------------------------------------------------- selection options

fn five(h: &mut H) {
    for i in 0..5 {
        let x = i * 10;
        h.ty(&["L", &format!("{x},0"), &format!("{x},10"), ""]);
    }
}

#[test]
fn selection_fence_and_help() {
    let mut h = H::new();
    five(&mut h);
    h.ty(&["E"]);
    assert_eq!(h.prompt(), "Select objects:", "the selection options stay out of the prompt");
    h.ty(&["?"]);
    assert!(h.said("Click objects or drag a window, then press Enter."), "? lists what \"Select objects\" takes");
    h.ty(&["F", "-5,5", "15,5", "", ""]);
    assert_eq!(h.count(), 3, "Fence: the two lines the fence crosses are erased");
    assert!(h.said("2 found"), "Fence reports how many it found");
}

#[test]
fn selection_remove_add_crossing() {
    let mut h = H::new();
    five(&mut h);
    h.ty(&["E", "ALL", "R"]);
    assert_eq!(h.prompt(), "Remove objects:", "R switches to \"Remove objects\"");
    h.click(20.0, 5.0);
    assert_eq!(h.sel().len(), 4, "a click in Remove mode takes the object out");
    h.ty(&["A"]);
    h.click(20.0, 5.0);
    assert_eq!(h.sel().len(), 5, "A adds again");
    h.ty(&["R", "C", "25,-1", "45,11"]);
    assert!(h.sel().len() == 3 && h.said("2 removed"), "Crossing in Remove mode takes out what it touches");
    h.ty(&[""]);
    assert_eq!(h.count(), 2, "and ERASE erases the rest");
}

#[test]
fn selection_window_and_previous() {
    let mut h = H::new();
    five(&mut h);
    h.ty(&["M", "W", "-1,-1", "11,11", "", "0,0", "100,0"]);
    assert_eq!(lines(&h).iter().filter(|e| e.0 >= 100.0).count(), 2, "Window: what is fully inside is moved");
    h.ty(&["M", "P", "", "0,0", "0,50"]);
    assert_eq!(lines(&h).iter().filter(|e| e.1 >= 50.0).count(), 2, "Previous: the same two objects again");
    h.ty(&["E", "P", ""]);
    assert_eq!(h.count(), 3, "Previous after a move erases them");
    h.ty(&["E", "P"]);
    assert!(h.said("There is no previous selection yet."), "Previous with nothing left says so");
    h.ty(&[""]);
}

#[test]
fn fence_undo_and_esc() {
    let mut h = H::new();
    five(&mut h);
    h.ty(&["E", "F", "-5,5", "5,5", "U", "-5,8", "15,8", "U"]);
    assert!(h.eng.running() == Some("ERASE") && h.eng.expects() == Some(Kind::Point), "Undo takes back the last fence point");
    h.eng.escape();
    assert!(h.count() == 5 && !h.eng.busy(), "Esc while fencing cancels the command");
}

// ---------------------------------------------------------------------------------------------------- ZOOM

#[test]
fn zoom_previous_scale_center() {
    let mut h = H::new();
    h.log.borrow_mut().view = Some((0.0, 0.0, 100.0, 50.0));
    h.ty(&["Z", "2x"]);
    h.ty(&["Z", "0.5"]);
    h.ty(&["Z", "S", "3X"]);
    assert_eq!(h.log.borrow().calls.join("|"), "by 2|by 0.5|by 3", "ZOOM 2x, 0.5 and Scale 3X zoom by a factor");
    h.ty(&["Z", "P"]);
    h.ty(&["Z", "P"]);
    assert!(h.said("There is no previous view yet."), "ZOOM P goes back; with nothing left it says so");
    h.ty(&["Z", "C", "10,10", "20"]);
    assert!(
        h.log.borrow().calls.contains(&"win -10 0 30 20 true".to_string()),
        "ZOOM Center: point and height (the width follows the screen)"
    );
    h.ty(&["Z", "E"]);
    h.ty(&["Z", ""]);
    assert_eq!(h.log.borrow().calls.iter().filter(|c| *c == "extents").count(), 2, "ZOOM Extents, and Enter");
    h.ty(&["Z", "W", "0,0", "4,3"]);
    assert!(h.log.borrow().calls.contains(&"win 0 0 4 3 false".to_string()), "ZOOM Window");
}

// ---------------------------------------------------------------------------------------------------- tangents

fn tan(x: f64, y: f64, cx: f64, cy: f64, r: f64, nx: f64, ny: f64) -> (P2, Tan) {
    (P2::new(x, y), Tan { c: Circ { cx, cy, r }, near: P2::new(nx, ny) })
}

#[test]
fn line_from_deferred_tangents() {
    let mut h = H::new();
    h.ty(&["L"]);
    let (p, t) = tan(0.0, 5.0, 0.0, 0.0, 5.0, 0.0, 6.0);
    h.eng.click(p, Some(t), p);
    let (p, t) = tan(20.0, 5.0, 20.0, 0.0, 5.0, 20.0, 6.0);
    h.eng.click(p, Some(t), p);
    h.ty(&[""]);
    let l = lines(&h);
    assert!(
        l.len() == 1 && near(l[0].1, 5.0) && near(l[0].3, 5.0) && near(l[0].0, 0.0) && near(l[0].2, 20.0),
        "LINE from Tangent to Tangent: the line touching both circles"
    );
    h.ty(&["L"]);
    let (p, t) = tan(0.0, 5.0, 0.0, 0.0, 5.0, 0.0, 6.0);
    h.eng.click(p, Some(t), p);
    h.ty(&["10,0", ""]);
    let l2 = lines(&h)[1];
    assert!(
        near(l2.0.hypot(l2.1), 5.0) && near(l2.0, 2.5) && l2.1 > 0.0 && near(l2.2, 10.0),
        "LINE from Tangent to a point: the touch point on the picked side"
    );
}

fn tl(x1: f64, y1: f64, x2: f64, y2: f64) -> Curve {
    let l = (x2 - x1).hypot(y2 - y1);
    Curve::L { x: x1, y: y1, dx: (x2 - x1) / l, dy: (y2 - y1) / l }
}
fn tc(cx: f64, cy: f64, r: f64) -> Curve {
    Curve::C { cx, cy, r }
}
fn p(x: f64, y: f64) -> P2 {
    P2::new(x, y)
}
fn eq(k: Option<cc_engine::tancircle::Circle>, x: f64, y: f64, r: f64) -> bool {
    k.is_some_and(|k| near(k.cx, x) && near(k.cy, y) && near(k.r, r))
}

#[test]
fn tangent_circle_math() {
    assert!(
        eq(circle_ttr(&tl(0.0, 0.0, 10.0, 0.0), p(5.0, 0.0), &tl(0.0, 0.0, 0.0, 10.0), p(0.0, 5.0), 2.0), 2.0, 2.0, 2.0),
        "TTR line–line: r 2 in the corner picked"
    );
    assert!(
        eq(circle_ttr(&tl(0.0, 0.0, 10.0, 0.0), p(5.0, 0.0), &tl(0.0, 0.0, 0.0, -10.0), p(0.0, -5.0), 2.0), 2.0, -2.0, 2.0),
        "… the other corner"
    );
    assert!(
        eq(circle_ttr(&tl(-20.0, 0.0, 20.0, 0.0), p(3.0, 0.0), &tc(0.0, 10.0, 5.0), p(2.0, 5.5), 3.0), 15f64.sqrt(), 3.0, 3.0),
        "TTR line–circle"
    );
    assert!(
        eq(circle_ttr(&tc(0.0, 0.0, 5.0), p(4.0, 3.0), &tc(20.0, 0.0, 5.0), p(16.0, 3.0), 6.0), 10.0, 21f64.sqrt(), 6.0),
        "TTR circle–circle outside"
    );
    let ins = circle_ttr(&tc(0.0, 0.0, 20.0), p(0.0, 19.0), &tc(0.0, 12.0, 3.0), p(0.0, 15.2), 4.0).unwrap();
    assert!(near(ins.cx.hypot(ins.cy), 16.0) && near(ins.cx.hypot(ins.cy - 12.0), 7.0), "TTR circle–circle inside");
    assert!(circle_ttr(&tc(0.0, 0.0, 5.0), p(4.0, 3.0), &tc(40.0, 0.0, 5.0), p(36.0, 3.0), 6.0).is_none(), "TTR too far apart: none");
    let inr = 10.0 - SQRT_2 * 5.0;
    assert!(
        eq(
            circle_ttt(
                &tl(0.0, 0.0, 10.0, 0.0),
                p(3.0, 0.0),
                &tl(0.0, 0.0, 0.0, 10.0),
                p(0.0, 3.0),
                &tl(10.0, 0.0, 0.0, 10.0),
                p(5.0, 5.0)
            ),
            inr,
            inr,
            inr
        ),
        "TTT incircle"
    );
    let ex =
        circle_ttt(&tl(0.0, 0.0, 10.0, 0.0), p(14.0, 0.0), &tl(0.0, 0.0, 0.0, 10.0), p(0.0, 14.0), &tl(10.0, 0.0, 0.0, 10.0), p(7.0, 3.0))
            .unwrap();
    assert!(ex.r > 10.0 && ex.cx > 10.0 && ex.cy > 10.0, "TTT an excircle");
    let cs = [tc(0.0, 0.0, 1.0), tc(10.0, 0.0, 1.0), tc(5.0, 8.0, 1.0)];
    let k = circle_ttt(&cs[0], p(0.6, 0.8), &cs[1], p(9.4, 0.8), &cs[2], p(5.0, 7.0)).unwrap();
    assert!(
        cs.iter().all(|o| {
            let Curve::C { cx, cy, .. } = o else { return false };
            let d = (k.cx - cx).hypot(k.cy - cy);
            near(d, k.r + 1.0) || near(d, (k.r - 1.0).abs())
        }),
        "TTT three circles"
    );
    let mix =
        circle_ttt(&tl(-20.0, 0.0, 20.0, 0.0), p(0.0, 0.0), &tc(-6.0, 6.0, 2.0), p(-4.0, 6.0), &tc(6.0, 6.0, 2.0), p(4.0, 6.0)).unwrap();
    assert!(near(mix.cy.abs(), mix.r) && near((mix.cx + 6.0).hypot(mix.cy - 6.0), mix.r + 2.0), "TTT a line and two circles");
    assert!(
        circle_ttt(&tl(0.0, 0.0, 10.0, 0.0), p(3.0, 0.0), &tl(0.0, 5.0, 10.0, 5.0), p(3.0, 5.0), &tl(0.0, 10.0, 10.0, 10.0), p(5.0, 10.0))
            .is_none(),
        "TTT parallel lines: none"
    );
}

#[test]
fn tangent_circle_commands() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "100,0", "", "L", "0,0", "0,100", ""]);
    h.ty(&["C", "T"]);
    h.click(50.0, 0.0);
    h.click(0.0, 50.0);
    h.ty(&["10"]);
    let cs = circles(&h);
    assert!(cs.len() == 1 && near(cs[0].0, 10.0) && near(cs[0].1, 10.0) && near(cs[0].2, 10.0), "CIRCLE T: two clicks and a radius");
    h.ty(&["TTR"]);
    h.click(50.0, 0.0);
    h.click(0.0, 50.0);
    h.ty(&[""]);
    let cs = circles(&h);
    assert!(cs.len() == 2 && near(cs[1].2, 10.0), "TTR takes the last radius on Enter");
    h.ty(&["L", "100,0", "0,100", ""]);
    h.ty(&["C", "TTT"]);
    h.click(30.0, 0.0);
    h.click(0.0, 30.0);
    h.click(50.0, 50.0);
    let cs = circles(&h);
    let r = 100.0 - 50.0 * SQRT_2;
    assert!(
        cs.len() == 3 && near(cs[2].0, r) && near(cs[2].1, r) && near(cs[2].2, r),
        "CIRCLE TTT: the triangle's incircle by three picks"
    );
    h.ty(&["C", "300,0", "5", "C", "340,0", "5"]);
    h.ty(&["C", "T"]);
    h.click(304.0, 3.0);
    h.click(336.0, 3.0);
    h.ty(&["6"]);
    assert!(h.said("Circle does not exist."), "no circle of that radius fits");
}

// ---------------------------------------------------------------------------------------------------- UCS

#[test]
fn typed_points_and_text_follow_the_ucs() {
    let mut h = H::load(json!({ "ucs": { "current": { "x": 0, "y": 0, "ang": PI / 2.0 } } }));
    h.ty(&["L", "0,0", "10,0", "@0,5", ""]);
    let ls = lines(&h);
    assert!(
        ls.len() == 2 && near(ls[0].2, 0.0) && near(ls[0].3, 10.0) && near(ls[1].2, -5.0) && near(ls[1].3, 10.0),
        "typed x,y and @dx,dy are in the UCS"
    );
    h.ty(&["L", "10<0", "*10,0", ""]);
    let l3 = lines(&h)[2];
    assert!(
        near(l3.0, 0.0) && near(l3.1, 10.0) && near(l3.2, 10.0) && near(l3.3, 0.0),
        "d<a from the UCS origin along its X axis; * means world coordinates"
    );
    let mut t = H::load(json!({ "ucs": { "current": { "x": 0, "y": 0, "ang": PI / 6.0 } } }));
    t.ty(&["DT", "0,0", "2.5", "", "Along the UCS", ""]);
    let tx = t.all().pop().unwrap();
    assert!(
        matches!(&tx.geo, Geo::Text(x) if near(x.rot.unwrap_or(0.0), PI / 6.0)),
        "new text runs along the UCS X axis (its default angle)"
    );
}

// ---------------------------------------------------------------------------------------------------- engine edges

#[test]
fn polygon_sides_are_capped_and_hostile_input_is_refused() {
    let mut h = H::new();
    h.ty(&["POL", "1e9"]);
    assert!(!h.eng.busy() && h.count() == 0, "a huge side count is refused, not attempted");
    h.ty(&["POL", "1024", "0,0", "", "5,0"]);
    assert!(matches!(&h.all()[0].geo, Geo::Poly(p) if p.pts.len() == 1024));
    for junk in ["@", "<", "1,,2", "\u{0}", "9e999,1", "@1e308<1e308", "--5", "1/0,1", "'", "\"", "#*@", "1'2'3\""] {
        h.ty(&["L", junk]);
        h.eng.escape();
    }
    assert_eq!(h.count(), 1);
}

#[test]
fn escape_mid_select_option_restores_and_ends() {
    let mut h = H::new();
    five(&mut h);
    h.ty(&["M", "W", "0,0"]);
    assert!(h.eng.escape());
    assert!(!h.eng.busy() && h.said("*Cancel*"));
    assert!(!h.eng.escape(), "Esc with nothing waiting does nothing");
    h.ty(&["U"]);
    assert_eq!(h.count(), 4, "UNDO takes back the last LINE");
    h.ty(&["REDO"]);
    assert_eq!(h.count(), 5);
    assert!(h.said("Redid LINE"));
}

/// LAYERSTATE (SER159, 0.12.1 ORS3.8): a state remembers every layer's flags, a restore puts them back for the
/// properties asked for, and the whole restore is one undo step.
#[test]
fn layerstate_saves_and_restores_every_layer_as_one_undo_step() {
    let mut h = H::load(json!({
        "layers": [
            {"name": "0"},
            {"name": "WALLS", "on": false, "frozen": true},
            {"name": "DIMS", "locked": true}
        ],
        "current": {"layer": "DIMS"}
    }));
    let depth = h.undo_depth();
    h.ty(&["LAYERSTATE", "S", "Plan", ""]);
    assert!(h.said("Layer state Plan saved (3 layers)."), "{:?}", h.printed());
    // change what the state recorded: WALLS on and thawed, DIMS unlocked
    {
        let mut d = h.eng.doc_mut();
        d.change("EDIT", |d| {
            let mut t = d.layer_state();
            for l in &mut t.list {
                match l.name.as_str() {
                    "WALLS" => {
                        l.on = true;
                        l.frozen = false;
                    }
                    "DIMS" => l.locked = false,
                    _ => {}
                }
            }
            d.set_layer_state(&t)
        })
        .expect("an edit");
    }
    let depth_after_edit = h.undo_depth();
    assert_eq!(depth_after_edit, depth + 2, "the save and the edit are each a step");
    h.ty(&["-LAYERSTATE", "R", "plan", "A", "N"]);
    assert!(h.said("Layer state Plan restored: 3 layers read, 2 changed."), "{:?}", h.printed());
    let d = h.eng.doc();
    let walls = d.layers.get("WALLS").expect("WALLS");
    assert!(!walls.on && walls.frozen, "WALLS came back off and frozen");
    let dims = d.layers.get("DIMS").expect("DIMS");
    assert!(dims.locked, "DIMS came back locked");
    drop(d);
    assert_eq!(h.undo_depth(), depth_after_edit + 1, "the restore is one step");
    // and one undo is enough to take it back
    h.ty(&["UNDO"]);
    let d = h.eng.doc();
    assert!(d.layers.get("WALLS").is_some_and(|l| l.on && !l.frozen), "the undo put the edit back, not a half restore");
}

/// -LAYERSTATE Delete removes one state and keeps the others; the list prints what a state holds.
#[test]
fn layerstate_lists_deletes_and_refuses_a_missing_name() {
    let mut h = H::load(json!({"layers": [{"name": "0"}]}));
    h.ty(&["-LAYERSTATE", "S", "One", ""]);
    h.ty(&["-LAYERSTATE", "S", "Two", ""]);
    h.ty(&["-LAYERSTATE", "D", "one"]);
    assert!(h.said("Layer state One deleted."), "{:?}", h.printed());
    h.ty(&["-LAYERSTATE", "D", "gone"]);
    assert!(h.printed().iter().any(|p| p.contains("There is no layer state named gone.")), "{:?}", h.printed());
    h.ty(&["-LAYERSTATE", "?"]);
    assert!(h.printed().iter().any(|p| p.contains("Two") && p.contains("1 layers")), "{:?}", h.printed());
}

/// LAYERSTATE hands over to the window's dialog when the host has one (0.12.1 `host.layerStates`), and runs the prompts
/// when it has none - what the two tests above exercise.
#[test]
fn layerstate_opens_the_dialog_when_the_window_has_one() {
    let mut h = H::load(json!({"layers": [{"name": "0"}]}));
    h.log.borrow_mut().ls_dialog = true;
    h.ty(&["LAYERSTATE"]);
    assert_eq!(h.log.borrow().ls_called, Some(None), "the dialog was asked to open");
    assert!(h.printed().len() <= 1, "no prompts when the dialog takes it: {:?}", h.printed());
    // and the plain command still prompts
    h.log.borrow_mut().ls_dialog = false;
    h.ty(&["-LAYERSTATE"]);
    assert!(h.said("No layer states saved yet."), "{:?}", h.printed());
}

/// PAGESETUP (SER202, 0.12.1 ORS3.1): the reference's command only opens the window's dialog (`c.host.pageSetup`), so
/// with a host that has one the command prints nothing; with none it says page setups are not available here.
#[test]
fn pagesetup_opens_the_dialog_or_says_it_is_not_available() {
    let mut h = H::load(json!({"layers": [{"name": "0"}]}));
    h.ty(&["PAGESETUP"]);
    assert!(h.said("Page setups are not available here."), "{:?}", h.printed());
    let said_absent = |h: &H| h.printed().iter().filter(|p| p.contains("Page setups are not available here.")).count();
    assert_eq!(said_absent(&h), 1);
    h.log.borrow_mut().ps_dialog = true;
    h.ty(&["PSETUP"]);
    assert_eq!(h.log.borrow().ps_called, 2, "the dialog was asked to open, through the alias too");
    assert_eq!(said_absent(&h), 1, "no line when the dialog takes it: {:?}", h.printed());
}

/// PLOTSTYLES (SER203, 0.6 DC.14 / 0.12.1 ORS3.2): the command hands the editor the table the open sheet (or the
/// model) plots with, says why it cannot open one, and repeats the reference's line when a table was chosen.
#[test]
fn plotstyles_opens_the_editor_with_the_current_table() {
    let mut h = H::load(json!({
        "layers": [{ "name": "0" }],
        "meta": { "plotStyles": { "tables": [{ "name": "Site" }], "model": "Site" } }
    }));
    h.ty(&["PLOTSTYLES"]);
    assert!(h.said("The plot style table editor opens in the app's page."), "{:?}", h.printed());
    h.log.borrow_mut().pl_dialog = true;
    h.log.borrow_mut().pl_result = Some("Site".into());
    h.ty(&["STYLESMANAGER"]);
    assert_eq!(h.log.borrow().pl_current.as_deref(), Some("Site"), "the editor is told which table is current");
    let done = |h: &H| h.printed().iter().filter(|p| p.contains("Plot style tables closed.")).count();
    assert_eq!(done(&h), 1, "{:?}", h.printed());
    // closed with nothing chosen: no line
    h.log.borrow_mut().pl_result = None;
    h.ty(&["PSTABLES"]);
    assert_eq!(done(&h), 1, "no line when the editor closed with nothing chosen: {:?}", h.printed());
}

/// LAYERFILTER (S2, 0.12.1 `layerfilters.js`): a rule is saved by name, matched against the drawing's layers, and
/// deleted; the match is looked at again each time, so a new layer joins by itself.
#[test]
fn layerfilter_saves_a_rule_matches_and_deletes() {
    let mut h = H::load(json!({"layers": [{"name": "0"}, {"name": "WALLS", "color": 1}, {"name": "DIMS", "frozen": true}]}));
    // name, pattern, colour, linetype, on, frozen, locked, plot
    h.ty(&["-LAYERFILTER", "S", "Walls", "WALL*", "", "", "", "", "", ""]);
    assert!(h.printed().iter().any(|p| p.contains("saved") && p.contains("Walls")), "{:?}", h.printed());
    assert!(h.printed().iter().any(|p| p.contains("1 layers match")), "{:?}", h.printed());
    // the match prints the layers it lets through now
    h.ty(&["-LAYERFILTER", "M", "walls"]);
    assert!(h.printed().iter().any(|p| p == "WALLS"), "{:?}", h.printed());
    // a second rule on the switches
    h.ty(&["-LAYERFILTER", "S", "Frozen", "", "", "", "", "Y", "", ""]);
    h.ty(&["-LAYERFILTER", "M", "Frozen"]);
    assert!(h.printed().iter().any(|p| p == "DIMS"), "{:?}", h.printed());
    // deleting by a spelling the drawing does not have
    h.ty(&["-LAYERFILTER", "D", "frozen"]);
    assert!(h.printed().iter().any(|p| p.contains("deleted")), "{:?}", h.printed());
    h.ty(&["-LAYERFILTER", "D", "frozen"]);
    assert!(h.printed().iter().any(|p| p.contains("Give the filter a name")), "{:?}", h.printed());
}

/// XDLIST (S9, 0.12.1 `xdata-cmd.js`): the selected objects' extended data by application, with the reference's
/// exact lines and byte measure (measured by running 0.12.1's `linesOf` under node on the same store).
#[test]
fn xdlist_lists_by_application_and_says_when_there_is_none() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 0,
             "xd": {"ZED": [[1000, "z"]], "ALPHA": [[1070, 3], [1040, 1.5]]}},
            {"id": 2, "type": "line", "layer": "0", "x1": 0, "y1": 2, "x2": 1, "y2": 2}
        ]
    }));
    h.set_sel(&[1]);
    h.ty(&["XDLIST"]);
    for line in [
        "Line 1: 16349 bytes of extended data still free",
        "Application ALPHA: 2 items, 21 bytes",
        "  1. 1070 integer: 3",
        "  2. 1040 real: 1.5",
        "Application ZED: 1 items, 14 bytes",
        "  1. 1000 text: z",
    ] {
        assert!(h.said(line), "missing {line:?} in {:?}", h.printed());
    }
    // an object with no data is skipped; a selection of only such objects gets the reference's line
    h.set_sel(&[2]);
    h.ty(&["XDLIST"]);
    assert!(h.said("No extended data on the 1 selected objects."), "{:?}", h.printed());
    // CadCraft's own records are listed too, and read-only
    h.set_sel(&[1]);
    {
        let mut d = h.eng.doc_mut();
        let mut e = d.get(1).cloned().expect("the line");
        let mut xd = e.extra.get("xd").and_then(serde_json::Value::as_object).cloned().unwrap_or_default();
        xd.insert("CADCRAFT_DEMO".into(), json!([[1000, "own"]]));
        e.extra.insert("xd".into(), serde_json::Value::Object(xd));
        d.change("TEST", |d| d.update(1, e)).expect("kept");
    }
    h.ty(&["XDLIST"]);
    assert!(h.said("Application CADCRAFT_DEMO (CadCraft's own, read only): 1 items, 16 bytes"), "{:?}", h.printed());
    // and XDATA refuses to write under it
    h.set_sel(&[1]);
    h.ty(&["XDATA", "CADCRAFT_DEMO"]);
    assert!(h.said("CADCRAFT_DEMO belongs to the program and cannot be changed."), "{:?}", h.printed());
}

/// XDATA (S9): add, list, edit and remove an application's data; each edit is one undo step, and the registration is
/// its own (as `registerApp` is). The reference's remove-past-the-end quirk is kept.
#[test]
fn xdata_adds_lists_edits_and_removes() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [{"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 0}]
    }));
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "A", "S", "hi", "D"]);
    assert!(h.said("Registered application MYAPP."), "{:?}", h.printed());
    assert!(h.said("Added the items to 1 objects under MYAPP."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1000, "hi"]]})));
    assert_eq!(h.undo_depth(), 1, "the command is one undo step (the registration is folded into it)");
    // List prints the header (the application's name counts 9 bytes) and the item
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "L"]);
    assert!(h.said("Application MYAPP: 1 items, 15 bytes"), "{:?}", h.printed());
    assert!(h.said("  1. 1000 text: hi"), "{:?}", h.printed());
    // Add a second item, change it, remove it
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "A", "I", "7", "D"]);
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1000, "hi"], [1070, 7]]})));
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "E", "2", "9"]);
    assert!(h.said("Changed item 2 of MYAPP on 1 objects."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1000, "hi"], [1070, 9]]})));
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "X", "1"]);
    assert!(h.said("Removed item 1 of MYAPP on 1 objects."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1070, 9]]})));
    // an item number past the end reports the removal and changes nothing (the reference leaves `{ ...e }`)
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "X", "9"]);
    assert!(h.said("Removed item 9 of MYAPP on 1 objects."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1070, 9]]})));
    // Replace puts the whole list in place of the old one
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "R", "S", "new", "D"]);
    assert!(h.said("Replaced the data under MYAPP on 1 objects."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1000, "new"]]})));
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "X", ""]);
    assert!(h.said("Removed MYAPP from 1 objects."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), None, "the last application takes the object's xd with it");
    // one undo takes the last edit back
    h.eng.doc_mut().undo();
    assert_eq!(xd_of(&h, 1), Some(json!({"MYAPP": [[1000, "new"]]})));
}

/// XDATA's refusals, word for word, and the reference's rule that the application is registered before the items are
/// validated (a rejected brace list leaves the registration behind).
#[test]
fn xdata_refuses_readonly_bad_names_and_unbalanced_braces() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [{"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 0}]
    }));
    h.set_sel(&[1]);
    h.ty(&["XDATA", "ACAD"]);
    assert!(h.said("ACAD belongs to the program and cannot be changed."), "{:?}", h.printed());
    h.set_sel(&[1]);
    h.ty(&["XDATA", "bad/name"]);
    assert!(h.printed().iter().any(|p| p.starts_with("That is not a usable application name")), "{:?}", h.printed());
    h.set_sel(&[1]);
    h.ty(&["XDATA", "BRA", "A", "B", "D"]);
    assert!(h.said("Registered application BRA."), "{:?}", h.printed());
    assert!(h.said("The control braces do not match. Every Begin needs an End."), "{:?}", h.printed());
    assert_eq!(xd_of(&h, 1), None, "the refused list changed nothing");
    assert!(cc_cad::xdata::registered(&h.eng.doc()).iter().any(|n| n == "BRA"), "but the registration stayed");
    h.set_sel(&[1]);
    h.ty(&["XDATA", "APP", "A", "D"]);
    assert!(h.said("No items given. Nothing changed."), "{:?}", h.printed());
    // a locked layer: "L" (Last) still reaches it, then XDATA's own filter refuses the targets
    let mut h2 = H::load(json!({
        "layers": [{"name": "0"}, {"name": "LOCKED", "locked": true}],
        "entities": [{"id": 1, "type": "line", "layer": "LOCKED", "x1": 0, "y1": 0, "x2": 1, "y2": 0}]
    }));
    h2.ty(&["XDATA", "L", ""]);
    assert!(h2.said("None of the selected objects can be changed (locked layers)."), "{:?}", h2.printed());
}

/// REGAPP (S9): Enter lists the registered names (CadCraft's own two first), a name is added once, and refusals use
/// the reference's words.
#[test]
fn regapp_lists_and_registers() {
    let mut h = H::new();
    h.ty(&["REGAPP", ""]);
    assert!(h.said("2 registered applications: ACAD, CADCRAFT"), "{:?}", h.printed());
    h.ty(&["REGAPP", "myapp"]);
    assert!(h.said("Registered application myapp."), "{:?}", h.printed());
    h.ty(&["REGAPP", "MYAPP"]);
    assert!(h.said("Application MYAPP is already registered."), "{:?}", h.printed());
    h.ty(&["REGAPP", "bad/name"]);
    assert!(h.printed().iter().any(|p| p.starts_with("That is not a usable application name")), "{:?}", h.printed());
    h.ty(&["REGAPP", ""]);
    assert!(h.said("3 registered applications: ACAD, CADCRAFT, myapp"), "{:?}", h.printed());
}

/// The data the model writes is an object's `xd`, which the DXF writer already carries (S5's unknown-key store):
/// save R12 and read it back, and the application and its items are there. The registered **names** do not travel
/// yet (cc-io-cad reads no APPID table into `doc.meta.regapps`); see docs/gaps.md.
#[test]
fn xdata_travels_through_a_dxf_save_and_open() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [{"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 0}]
    }));
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "A", "S", "hi", "D"]);
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "A", "R", "2.5", "D"]);
    h.set_sel(&[1]);
    h.ty(&["XDATA", "MYAPP", "A", "I", "-3", "D"]);
    let doc = h.eng.doc().clone();
    let (text, _report) = cc_io_cad::dxf_write::write_dxf(&doc).expect("R12 written");
    let back = cc_io_cad::dxf_read::read_dxf(&text).expect("R12 read back");
    let mut d2 = Doc::new();
    d2.load(&back);
    let line = d2.all().into_iter().find(|e| e.typ() == "line").expect("the line came back");
    assert_eq!(
        line.extra.get("xd"),
        Some(&json!({"MYAPP": [[1000, "hi"], [1040, 2.5], [1070, -3]]})),
        "the application and its items survived the save and the open"
    );
}

/// WP / CP at "Select objects" (0.12.1 `selectpoly-cmd.js`): the corners, U undoes one, Enter closes, and a window
/// polygon must hold the object **wholly** - an edge through it excludes it, which is what the first attempt here got
/// wrong.
#[test]
fn a_typed_polygon_selects_what_it_holds_or_touches() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 0},
            {"id": 2, "type": "line", "layer": "0", "x1": 100, "y1": 100, "x2": 110, "y2": 100}
        ]
    }));
    h.ty(&["ERASE", "WP", "-1,-10", "21,-10", "21,10", "-1,10", "", ""]);
    assert_eq!(h.count(), 1, "the line wholly inside went: {:?}", h.printed());
}

/// Selection cycling (0.12.1 ORS3.5): a click where several objects overlap goes through them, one per click, when the
/// setting is on; off, every click takes the top one.
#[test]
fn a_second_click_where_objects_overlap_takes_the_next_one() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 10},
            {"id": 2, "type": "line", "layer": "0", "x1": 0, "y1": 10, "x2": 10, "y2": 0}
        ]
    }));
    {
        let mut l = h.log.borrow_mut();
        l.under = vec![1, 2];
        l.cycling = true;
    }
    h.ty(&["ERASE"]);
    assert!(h.click(5.0, 5.0), "the first click takes the first object");
    assert!(h.click(5.0, 5.0), "the second, at the same point, takes the other");
    h.ty(&[""]);
    assert_eq!(h.count(), 0, "both overlapping objects were taken: {:?}", h.printed());
    // off, the same two clicks take the top object twice, which changes nothing the second time
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 10},
            {"id": 2, "type": "line", "layer": "0", "x1": 0, "y1": 10, "x2": 10, "y2": 0}
        ]
    }));
    h.log.borrow_mut().under = vec![1, 2];
    h.ty(&["ERASE"]);
    assert!(h.click(5.0, 5.0));
    assert!(h.click(5.0, 5.0));
    h.ty(&[""]);
    assert_eq!(h.count(), 1, "without cycling the second click does not reach the other object");
}

// ---- dimensions tied to objects and the text grip (0.12.1 S4a; dims-assoc.js, dimtext-grip.js) ----

fn dim_entity(h: &H, id: u64) -> Entity {
    h.eng.doc().get(id).expect("the dimension").clone()
}

fn dim_pt(e: &Entity, k: &str) -> P2 {
    if let Geo::Dim(d) = &e.geo { d.point(k).expect("the point") } else { panic!("not a dimension") }
}

fn dim_text(e: &Entity) -> (f64, f64, f64) {
    for q in cc_cad_geom::dims::dim_geometry(e) {
        if let Geo::Text(t) = &q.geo {
            return (t.x, t.y, t.rot.unwrap_or(0.0));
        }
    }
    panic!("a dimension has one text");
}

/// A dimension told which objects it measures (DIMREASSOCIATE) follows them when they move, and UNDO takes the
/// dimension back with the object as one step.
#[test]
fn a_dimension_tied_to_an_object_follows_it_and_undo_takes_both_back() {
    let mut h = H::new();
    h.ty(&["L", "0,0", "100,0", ""]);
    h.ty(&["DIMLINEAR", "0,0", "100,0", "50,20"]);
    let ids: Vec<u64> = h.all().iter().filter_map(|e| e.id).collect();
    let (line_id, dim_id) = (ids[0], ids[1]);
    h.set_sel(&[dim_id]);
    h.ty(&["DIMREASSOCIATE", "0,0", "100,0"]);
    assert!(h.said("Tied 2 dimension points to objects. They follow when the objects move."), "{:?}", h.printed());
    assert_eq!(cc_cad::dimassoc::link_count(&dim_entity(&h, dim_id)), 2);
    let steps = h.undo_depth();
    h.set_sel(&[line_id]);
    h.ty(&["MOVE", "0,0", "10,5"]);
    let e = dim_entity(&h, dim_id);
    assert!(near(dim_pt(&e, "p1").x, 10.0) && near(dim_pt(&e, "p1").y, 5.0), "{:?}", dim_pt(&e, "p1"));
    assert!(near(dim_pt(&e, "p2").x, 110.0) && near(dim_pt(&e, "p2").y, 5.0));
    // both ties moved the same way: the dimension line came along
    assert!(near(dim_pt(&e, "loc").x, 60.0) && near(dim_pt(&e, "loc").y, 25.0), "{:?}", dim_pt(&e, "loc"));
    assert_eq!(h.undo_depth(), steps + 1, "the follow is part of the MOVE's step, not a step of its own");
    h.ty(&["U"]);
    let e = dim_entity(&h, dim_id);
    assert!(near(dim_pt(&e, "p1").x, 0.0) && near(dim_pt(&e, "loc").x, 50.0), "UNDO brought the dimension back too");
    assert_eq!(cc_cad::dimassoc::link_count(&e), 2, "and the tie is still there");
}

/// DIMTEDIT: Left / Right / Center put the text beside the extension lines or back in the middle, Home takes the
/// hand-set text point (`tp`) and the style's `just` away, Angle turns it.
#[test]
fn dimtedit_moves_the_text_left_right_or_center_and_home_puts_it_back() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [{
            "id": 1, "type": "dim", "layer": "0", "kind": "linear",
            "p1": {"x": 0, "y": 0}, "p2": {"x": 100, "y": 0}, "loc": {"x": 50, "y": 20}, "rot": 0, "text": "",
            "tp": {"x": 40, "y": 30}, "st": {"just": 1}
        }]
    }));
    // the text grip's point is where the text is drawn
    let (x, y, _) = dim_text(&dim_entity(&h, 1));
    assert!(near(x, 40.0) && near(y, 30.0), "tp {x} {y}");
    h.set_sel(&[1]);
    h.ty(&["DIMTEDIT", "H"]);
    assert!(h.said("1 dimensions changed."), "{:?}", h.printed());
    let e = dim_entity(&h, 1);
    assert!(e.extra.get("tp").is_none(), "Home takes the hand-set point away");
    assert!(matches!(&e.geo, Geo::Dim(d) if d.st.as_ref().is_some_and(|s| s.get("just").is_none())));
    assert!(near(dim_text(&e).0, 50.0), "back to the middle: {}", dim_text(&e).0);
    h.set_sel(&[1]);
    h.ty(&["DIMTEDIT", "L"]);
    let e = dim_entity(&h, 1);
    assert!(matches!(&e.geo, Geo::Dim(d) if d.st.as_ref().and_then(|s| s.get("just")).and_then(|v| v.as_f64()) == Some(1.0)));
    assert!(dim_text(&e).0 < 25.0, "Left puts the text by the first extension line: {}", dim_text(&e).0);
    h.set_sel(&[1]);
    h.ty(&["DIMTEDIT", "R"]);
    assert!(dim_text(&dim_entity(&h, 1)).0 > 75.0, "Right puts it by the second");
    h.set_sel(&[1]);
    h.ty(&["DIMTEDIT", "C"]);
    assert!(near(dim_text(&dim_entity(&h, 1)).0, 50.0), "Center puts it back in the middle");
    h.set_sel(&[1]);
    h.ty(&["DIMTEDIT", "A", "30"]);
    let e = dim_entity(&h, 1);
    assert!(e.extra.get("trot").and_then(|v| v.as_f64()).is_some_and(|a| near(a, std::f64::consts::PI / 6.0)));
    assert!(near(dim_text(&e).2, std::f64::consts::PI / 6.0), "the drawn text turns too: {}", dim_text(&e).2);
}

/// DIMDISASSOCIATE frees a dimension a file brought tied, and it no longer follows.
#[test]
fn dimdisassociate_frees_the_dimension_and_it_no_longer_follows() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 100, "y2": 0,
             "xd": {"CADCRAFT_DSRC": [[1000, "dA"]]}},
            {"id": 2, "type": "dim", "layer": "0", "kind": "linear", "p1": {"x": 0, "y": 0}, "p2": {"x": 100, "y": 0},
             "loc": {"x": 50, "y": 20}, "rot": 0, "text": "",
             "assoc": {"p1": {"t": "dA", "g": "p1"}, "p2": {"t": "dA", "g": "p2"}}}
        ]
    }));
    h.set_sel(&[2]);
    h.ty(&["DIMDISASSOCIATE"]);
    assert!(h.said("Freed 1 dimensions from their objects (0 were not tied)."), "{:?}", h.printed());
    assert_eq!(cc_cad::dimassoc::link_count(&dim_entity(&h, 2)), 0);
    h.set_sel(&[1]);
    h.ty(&["MOVE", "0,0", "10,5"]);
    let e = dim_entity(&h, 2);
    assert!(near(dim_pt(&e, "p1").x, 0.0), "a freed dimension stays where it was put");
}

/// A radius dimension tied to its circle rides it (DIMREASSOCIATE's curve path), and DIMTEDIT says a radius keeps its
/// text where the style puts it.
#[test]
fn a_radius_dimension_tied_to_its_circle_follows_it() {
    let mut h = H::new();
    h.ty(&["C", "0,0", "5"]);
    h.ty(&["DIMRADIUS"]);
    assert!(h.click(5.0, 0.0), "the circle under the pick");
    h.ty(&["10,0"]);
    let ids: Vec<u64> = h.all().iter().filter_map(|e| e.id).collect();
    let (circle_id, dim_id) = (ids[0], ids[1]);
    h.set_sel(&[dim_id]);
    h.ty(&["DIMREASSOCIATE"]);
    assert!(h.click(0.0, 5.0), "a point on the circle away from the dimension's line");
    assert!(h.said("Tied 1 dimension points to objects. They follow when the objects move."), "{:?}", h.printed());
    h.set_sel(&[circle_id]);
    h.ty(&["MOVE", "0,0", "10,10"]);
    let e = dim_entity(&h, dim_id);
    assert!(near(dim_pt(&e, "c").x, 10.0) && near(dim_pt(&e, "c").y, 10.0), "the centre followed: {:?}", dim_pt(&e, "c"));
    assert!(near(dim_pt(&e, "p1").x, 15.0) && near(dim_pt(&e, "p1").y, 10.0));
    assert!(near(dim_pt(&e, "loc").x, 20.0) && near(dim_pt(&e, "loc").y, 10.0));
    h.set_sel(&[dim_id]);
    h.ty(&["DIMTEDIT", "L"]);
    assert!(h.said("1 dimensions are not linear or aligned: their text stays where the style puts it."), "{:?}", h.printed());
    assert!(h.said("1 dimensions changed."));
}

/// A dimension a file carries without a kind is not one of the reference's dimensions (`isDim` requires `e.kind`),
/// so the commands do not offer it and its record is left alone.
#[test]
fn a_dimension_with_no_kind_is_not_offered_to_the_commands() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [{
            "id": 1, "type": "dim", "layer": "0", "kind": "",
            "p1": {"x": 0, "y": 0}, "loc": {"x": 0, "y": 20},
            "assoc": {"p1": {"t": "dA", "g": "p1"}}
        }]
    }));
    h.set_sel(&[1]);
    h.ty(&["DIMDISASSOCIATE"]);
    assert!(h.said("No dimensions selected."), "{:?}", h.printed());
    assert_eq!(cc_cad::dimassoc::link_count(&dim_entity(&h, 1)), 1, "the record was not touched");
}

// ---- the rest of the dimension edits (0.12.1 S4b; dims-ors.js, dims-ors-cmd.js, dimkinds.js, decimalcomma.js) ----

/// A linear dimension 100 units across at `y`, as a file brings it.
fn linear_dim(id: u64, y: f64) -> serde_json::Value {
    json!({
        "id": id, "type": "dim", "layer": "0", "kind": "linear",
        "p1": {"x": 0, "y": 0}, "p2": {"x": 100, "y": 0}, "loc": {"x": 0, "y": y}, "rot": 0, "text": ""
    })
}

fn dim_loc(h: &H, id: u64) -> P2 {
    dim_pt(&dim_entity(h, id), "loc")
}

/// DIMSPACE: the base stays, the others line up at 1, 2 … × the spacing on the side they are on, and Auto is twice
/// the text height; 0 puts them in line with the base. One undo step.
#[test]
fn dimspace_lines_up_parallel_dimensions_at_the_spacing() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [linear_dim(1, 20.0), linear_dim(2, 40.0), linear_dim(3, 10.0)]
    }));
    h.ty(&["DIMSPACE"]);
    assert_eq!(h.prompt(), "Select base dimension:");
    assert!(h.click(50.0, 20.0), "the base's dimension line");
    assert_eq!(h.prompt(), "Select dimensions to space:");
    assert!(h.click(50.0, 40.0));
    assert!(h.click(50.0, 10.0));
    h.ty(&[""]);
    assert_eq!(h.prompt(), "Enter spacing value or Auto <Auto>:");
    h.ty(&[""]);
    assert!(h.said("Spaced 2 dimensions."), "{:?}", h.printed());
    // auto = 2 × 2.5 × 1 = 5: the +20 row to +5, the -10 row to -5
    assert!(near(dim_loc(&h, 2).y, 25.0), "{:?}", dim_loc(&h, 2));
    assert!(near(dim_loc(&h, 3).y, 15.0), "{:?}", dim_loc(&h, 3));
    assert!(near(dim_loc(&h, 1).y, 20.0), "the base stayed");
    // the whole command is one undo step
    h.ty(&["U"]);
    assert!(near(dim_loc(&h, 2).y, 40.0), "UNDO took the spacing back");

    // 0 lines every row up with the base (a fresh command: the selection is cleared at its end)
    h.ty(&["DIMSPACE"]);
    assert!(h.click(50.0, 20.0));
    assert!(h.click(50.0, 40.0));
    assert!(h.click(50.0, 10.0));
    h.ty(&[""]);
    h.ty(&["0"]);
    assert!(h.said("Spaced 2 dimensions."), "{:?}", h.printed());
    assert!(near(dim_loc(&h, 2).y, 20.0) && near(dim_loc(&h, 3).y, 20.0), "0 lines them up");
}

/// DIMSPACE's refusals: a base it cannot space, a spacing that is not a distance, and a selection with nothing
/// parallel to the base.
#[test]
fn dimspace_refuses_a_base_a_bad_spacing_and_nothing_parallel() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "dim", "layer": "0", "kind": "radius",
             "c": {"x": 0, "y": 0}, "p1": {"x": 10, "y": 0}, "loc": {"x": 20, "y": 0}, "text": ""},
            linear_dim(2, 20.0),
            linear_dim(3, 40.0)
        ]
    }));
    h.ty(&["DIMSPACE"]);
    assert!(h.click(15.0, 0.0), "the radius dimension's leader line");
    assert!(h.said("Pick a linear, aligned, angular or arc length dimension."), "{:?}", h.printed());
    assert_eq!(h.prompt(), "Select base dimension:", "the command asks again");
    assert!(h.click(50.0, 20.0));
    assert!(h.click(50.0, 40.0));
    h.ty(&[""]);
    h.ty(&["x"]);
    assert!(h.said("That is not a spacing. Type a distance (0 lines them up) or Auto."), "{:?}", h.printed());

    // nothing parallel: a rotated row and the base
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            linear_dim(1, 20.0),
            {"id": 2, "type": "dim", "layer": "0", "kind": "linear",
             "p1": {"x": 0, "y": 0}, "p2": {"x": 100, "y": 0}, "loc": {"x": 0, "y": 40}, "rot": 1, "text": ""}
        ]
    }));
    h.ty(&["DIMSPACE"]);
    assert!(h.click(50.0, 20.0));
    h.ty(&["ALL", ""]);
    h.ty(&["5"]);
    assert!(h.said("None of those dimensions is parallel to the base dimension."), "{:?}", h.printed());
}

/// DIMJOGGED: a line is not a curve, a circle is; the override point and the jog location make a `jogged` dimension
/// of the true radius, written `R…`, remembered as the last dimension.
#[test]
fn dimjogged_makes_a_jogged_radius_from_the_curve_under_the_pick() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 100, "y2": 0},
            {"id": 2, "type": "circle", "layer": "0", "cx": 10, "cy": 20, "r": 5}
        ]
    }));
    h.ty(&["DIMJOGGED"]);
    assert_eq!(h.prompt(), "Select arc or circle:");
    assert!(h.click(50.0, 0.0), "the line under the pick");
    assert!(h.said("Pick an arc, a circle or the arc segment of a polyline."), "{:?}", h.printed());
    assert!(h.click(15.0, 20.0), "the circle under the pick");
    assert_eq!(h.prompt(), "Specify center location override:");
    h.ty(&["100,100"]);
    assert_eq!(h.prompt(), "Specify jog location:");
    h.ty(&["60,60"]);
    assert!(h.said("Dimension text = R5"), "{:?}", h.printed());
    let dim = h.all().into_iter().find(|e| matches!(e.geo, Geo::Dim(_))).expect("the jogged dimension");
    let Geo::Dim(d) = &dim.geo else { panic!("a dimension") };
    assert_eq!(d.kind(), "jogged");
    assert_eq!(
        (d.c, d.p1, d.p2, d.loc),
        (Some(P2::new(10.0, 20.0)), Some(P2::new(15.0, 20.0)), Some(P2::new(100.0, 100.0)), Some(P2::new(60.0, 60.0)))
    );
    assert_eq!(cc_cad_geom::dims::format_measure(&dim, None), "R5");
    assert_eq!(h.eng.state().memo.last_dim, dim.id, "the last dimension, for DIMCONTINUE");
}

/// DIMBREAK Auto: an object crossing the dimension's line makes a gap half a gap wide each way, the record is the
/// reference's `brk.au`, the drawn line loses that piece, and Remove takes the record off. A dimension nothing crosses
/// is still marked automatic.
#[test]
fn dimbreak_auto_cuts_where_objects_cross_and_remove_takes_the_gaps_off() {
    let crossing = json!({
        "layers": [{"name": "0"}],
        "entities": [
            linear_dim(1, 20.0),
            {"id": 2, "type": "line", "layer": "0", "x1": 50, "y1": -100, "x2": 50, "y2": 100}
        ]
    });
    let mut h = H::load(crossing.clone());
    h.set_sel(&[1]);
    h.ty(&["DIMBREAK", "A"]);
    assert!(h.said("Added 1 breaks to 1 dimensions."), "{:?}", h.printed());
    let e = dim_entity(&h, 1);
    assert_eq!(e.extra.get("brk"), Some(&json!({ "auto": true, "au": [[2, 0.48125, 0.51875]] })));
    let lines: Vec<(f64, f64, f64, f64)> = cc_cad_geom::dims::dim_geometry(&e)
        .iter()
        .filter_map(|q| if let Geo::Line(l) = &q.geo { Some((l.x1, l.y1, l.x2, l.y2)) } else { None })
        .collect();
    assert!(lines.iter().any(|l| near(l.0, 0.0) && near(l.2, 48.125) && near(l.1, 20.0)), "{lines:?}");
    assert!(lines.iter().any(|l| near(l.0, 51.875) && near(l.2, 100.0)), "{lines:?}");
    h.set_sel(&[1]);
    h.ty(&["DIMBREAK", "R"]);
    assert!(h.said("Removed the breaks from 1 dimensions."), "{:?}", h.printed());
    assert_eq!(dim_entity(&h, 1).extra.get("brk"), None);

    // nothing crosses it: still an automatic record, with no gaps
    let mut h = H::load(json!({ "layers": [{"name": "0"}], "entities": [linear_dim(1, 20.0)] }));
    h.set_sel(&[1]);
    h.ty(&["DIMBREAK", "A"]);
    assert!(h.said("Added 0 breaks to 1 dimensions."), "{:?}", h.printed());
    assert_eq!(dim_entity(&h, 1).extra.get("brk"), Some(&json!({ "auto": true })));
}

/// DIMBREAK Manual: two picked points on the line nearest the first; one dimension at a time; the same point twice
/// makes no break.
#[test]
fn dimbreak_manual_cuts_between_two_points() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [linear_dim(1, 20.0)]
    }));
    h.set_sel(&[1]);
    h.ty(&["DIMBREAK", "M", "40,20", "60,20"]);
    assert!(h.said("Added 1 breaks to 1 dimensions."), "{:?}", h.printed());
    assert_eq!(dim_entity(&h, 1).extra.get("brk"), Some(&json!({ "man": [[2, 0.4, 0.6]] })));
    // the same place twice is no break
    h.set_sel(&[1]);
    h.ty(&["DIMBREAK", "M", "50,20", "50,20"]);
    assert!(h.said("The two points are at the same place on the dimension."), "{:?}", h.printed());
    // one dimension at a time
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [linear_dim(1, 20.0), linear_dim(2, 40.0)]
    }));
    h.set_sel(&[1, 2]);
    h.ty(&["DIMBREAK", "M"]);
    assert!(h.said("Manual breaks work on one dimension at a time. Select one dimension."), "{:?}", h.printed());
}

/// The decimal comma (ORS2.7): typed numbers, distances and angles read a comma as the decimal mark; a point uses a
/// semicolon between x and y and keeps a lone comma as x,y (the cursor boxes are off here); a text prompt keeps its
/// text as typed. Off, nothing changes.
#[test]
fn the_decimal_comma_reads_typed_input_by_the_kind_of_question() {
    let mut h = H::new();
    assert!(!h.eng.decimal_comma());
    h.eng.set_decimal_comma(true);
    // a distance: a circle's radius
    h.ty(&["C", "0,0", "2,5"]);
    let cs = circles(&h);
    assert!(cs.iter().any(|c| near(c.2, 2.5)), "the radius is 2,5 = 2.5: {cs:?}");
    // a point: x;y with decimal commas
    h.ty(&["L", "2,5;3,5", "5,5;5,5", ""]);
    let line = lines(&h).pop().expect("the line");
    assert!(near(line.0, 2.5) && near(line.1, 3.5) && near(line.2, 5.5) && near(line.3, 5.5), "{line:?}");
    // polar: d<a with a decimal comma in both
    h.ty(&["L", "0,0", "@2,5<45,5", ""]);
    let line = lines(&h).pop().expect("the line");
    let a = 45.5f64.to_radians();
    assert!(near(line.2, 2.5 * a.cos()) && near(line.3, 2.5 * a.sin()), "{line:?}");
    // boxes off: a lone comma is still x,y
    h.ty(&["L", "1,5;2,5", "3,4", ""]);
    let line = lines(&h).pop().expect("the line");
    assert!(near(line.0, 1.5) && near(line.1, 2.5) && near(line.2, 3.0) && near(line.3, 4.0), "{line:?}");
    // a text question keeps its text, while its height and angle took the rule
    h.ty(&["TEXT", "0,0", "2,5", "0", "2,5", ""]);
    let text = h.all().into_iter().find_map(|e| if let Geo::Text(t) = e.geo { Some(t) } else { None }).expect("the text");
    assert_eq!(text.s, "2,5", "a text prompt is not a number prompt");
    assert!(near(text.h, 2.5), "the height was a number prompt");
}

/// The automatic gaps are not a snapshot: an object that moves takes them with it, in the MOVE's own undo step
/// (dims-assoc.js works `brk.auto` dimensions out again on every change), and UNDO puts them back.
#[test]
fn dimbreak_auto_gaps_follow_a_moved_object() {
    let mut h = H::load(json!({
        "layers": [{"name": "0"}],
        "entities": [
            linear_dim(1, 20.0),
            {"id": 2, "type": "line", "layer": "0", "x1": 50, "y1": -100, "x2": 50, "y2": 100}
        ]
    }));
    h.set_sel(&[1]);
    h.ty(&["DIMBREAK", "A"]);
    assert!(h.said("Added 1 breaks to 1 dimensions."), "{:?}", h.printed());
    assert_eq!(dim_entity(&h, 1).extra.get("brk"), Some(&json!({ "auto": true, "au": [[2, 0.48125, 0.51875]] })));
    let steps = h.undo_depth();
    h.set_sel(&[2]);
    h.ty(&["MOVE", "50,0", "70,0"]);
    assert_eq!(
        dim_entity(&h, 1).extra.get("brk"),
        Some(&json!({ "auto": true, "au": [[2, 0.68125, 0.71875]] })),
        "the gap followed the line to x = 70"
    );
    assert_eq!(h.undo_depth(), steps + 1, "the new gaps are part of the MOVE's step");
    h.ty(&["U"]);
    assert_eq!(
        dim_entity(&h, 1).extra.get("brk"),
        Some(&json!({ "auto": true, "au": [[2, 0.48125, 0.51875]] })),
        "UNDO put the gaps back with the line"
    );
}

// ---------------------------------------------------------------------------------------------------- block parameters

/// A drawing with one parametric block and one reference of it.
fn blockparams_drawing() -> serde_json::Value {
    json!({
        "blocks": [{
            "name": "DOOR", "base": { "x": 0, "y": 0 },
            "entities": [{ "type": "line", "x1": 0, "y1": 0, "x2": 10, "y2": 0, "bpk": 5 }],
            "bp": {
                "params": [{ "name": "W", "expr": "300", "min": 100, "max": 900, "step": 50 }],
                "vis": [{ "name": "Type", "objects": [5], "states": [{ "name": "A", "show": [5] }, { "name": "B", "show": [] }] }]
            }
        }],
        "entities": [{ "type": "insert", "block": "DOOR", "x": 0, "y": 0 }]
    })
}
fn select_insert(h: &H) -> u64 {
    let id = h.all().iter().find_map(|e| if matches!(e.geo, Geo::Insert(_)) { e.id } else { None }).expect("an insert");
    h.set_sel(&[id]);
    id
}

#[test]
fn bparams_lists_and_edits_a_selected_blocks_parameters() {
    let mut h = H::load(blockparams_drawing());
    select_insert(&h);
    h.ty(&["BPARAMS", "P", "N", "4", "N", "D"]);
    assert!(h.said("Parameters of block DOOR:"), "{:?}", h.printed());
    assert!(h.said("  W = 300  (number) → 300"), "{:?}", h.printed());
    assert!(h.said("  N = 4  (number) → 4"), "{:?}", h.printed());
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("the block has parameters");
    assert_eq!(bp.params.len(), 2);
    assert_eq!(bp.params[1].name, "N");
    assert_eq!(bp.params[1].expr, "4");
    assert_eq!(h.undo_depth(), 1, "one edit is one undo step on the definition");
    // a known name edits that parameter; X removes it
    h.ty(&["-BPARAMS", "P", "N", "X", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters stay");
    assert_eq!(bp.params.len(), 1, "the definition still has W");
    // and a name no block has is refused with the reference's line
    h.set_sel(&[]);
    h.ty(&["BPARAMS", "NoSuchBlock"]);
    assert!(h.said("There is no block called NoSuchBlock."), "{:?}", h.printed());
}

#[test]
fn bparams_gives_a_reference_its_own_value_and_visibility() {
    let mut h = H::load(blockparams_drawing());
    let id = select_insert(&h);
    h.ty(&["BPARAMS", "R", "W", "400", "D"]);
    let e = h.eng.doc().get(id).cloned().expect("the reference");
    let Geo::Insert(i) = &e.geo else { panic!("an insert") };
    let bp = i.bp.as_ref().expect("its own values");
    assert_eq!(bp.vals.get("W").and_then(|v| v.as_str()), Some("400"));
    assert_eq!(h.undo_depth(), 1);
    // a visibility state, and the definition's own value leaves nothing
    h.ty(&["-BPARAMS", "R", "Type", "B", "D"]);
    let e = h.eng.doc().get(id).cloned().expect("the reference");
    if let Geo::Insert(i) = &e.geo {
        assert_eq!(i.bp.as_ref().and_then(|b| b.vis.get("Type")).and_then(|v| v.as_str()), Some("B"));
    }
    h.ty(&["-BPARAMS", "R", "W", "300", "D"]);
    let e = h.eng.doc().get(id).cloned().expect("the reference");
    if let Geo::Insert(i) = &e.geo {
        assert!(i.bp.as_ref().and_then(|b| b.vals.get("W")).is_none(), "the definition's value leaves no override");
    }
}

#[test]
fn pblock_adds_a_stretch_that_the_geometry_obeys() {
    let mut h = H::load(blockparams_drawing());
    select_insert(&h);
    h.ty(&["PBLOCK", "S"]);
    assert!(h.click(0.0, -1.0), "the first corner");
    assert!(h.click(100.0, 1.0), "the opposite corner");
    h.ty(&["W - 10", "0", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters");
    assert_eq!(bp.acts.len(), 1);
    assert_eq!(bp.acts[0].t, "stretch");
    assert_eq!(bp.acts[0].vals.get("dx").and_then(|v| v.as_str()), Some("W - 10"));
    let values = cc_cad::blockparams::eval_params(&bp, None);
    let blk = h.eng.doc().blocks.get("DOOR").cloned().expect("the block");
    let out = cc_cad_geom::blockparams::apply_acts(&bp, &blk.entities, &values);
    assert_eq!(out.problems, vec![]);
    let Geo::Line(l) = &out.parts[0].geo else { panic!("a line") };
    assert_eq!((l.x1, l.x2), (290.0, 300.0), "W = 300: the frame's points move by 290");
    assert_eq!(out.parts[0].id, blk.entities[0].id, "the block's own objects are not changed");
    assert_eq!(h.undo_depth(), 1, "one action is one undo step");
}

#[test]
fn pblock_adds_grips_size_tables_and_value_sets() {
    let mut h = H::load(blockparams_drawing());
    select_insert(&h);
    // a size table, a row at a time
    h.ty(&["PBLOCK", "T", "Sizes", "W", "Small = 200", "", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters");
    assert_eq!(bp.tables.len(), 1);
    assert_eq!(bp.tables[0].name, "Sizes");
    assert_eq!(bp.tables[0].rows[0].name, "Small");
    assert_eq!(bp.tables[0].rows[0].vals, vec!["200".to_string()]);
    // the values the parameter may take
    h.ty(&["PBLOCK", "V", "W", "100..500 step 10", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters");
    assert_eq!((bp.params[0].min, bp.params[0].max, bp.params[0].step), (Some(100.0), Some(500.0), Some(10.0)));
    // a linear grip
    h.ty(&["PBLOCK", "G", "L", "W", "R", "1", "T", "W", "0", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters");
    assert_eq!(bp.grips.len(), 1);
    assert_eq!(bp.grips[0].t, "linear");
    assert_eq!(bp.grips[0].param.as_deref(), Some("W"));
    assert_eq!(bp.grips[0].x, "W");
    // remove the grip, then the table
    h.ty(&["PBLOCK", "X", "G", "1", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters");
    assert!(bp.grips.is_empty(), "the grip was removed");
    h.ty(&["PBLOCK", "X", "T", "Sizes", "D"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters");
    assert!(bp.tables.is_empty(), "the table was removed");
}

#[test]
fn bparams_in_the_block_editor_are_kept_by_bclose() {
    let mut h = H::load(blockparams_drawing());
    h.ty(&["BEDIT", "DOOR"]);
    h.ty(&["BPARAMS", "P", "N", "4", "N", "D"]);
    h.ty(&["BCLOSE", "S"]);
    let bp = h.eng.doc().blocks.get("DOOR").and_then(|b| b.bp.clone()).expect("parameters survive Save");
    assert_eq!(bp.params.len(), 2);
    assert_eq!(bp.params[1].name, "N");
    assert_eq!(bp.params[1].expr, "4");
}
