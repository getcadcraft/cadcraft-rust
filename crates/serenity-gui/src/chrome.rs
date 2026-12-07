//! The window's chrome: the bands and docks of Richard's mockup, drawn into the same raster as the drawing.
//!
//! Two reasons this is a module of its own rather than more code in `lib.rs`. First, it is geometry: every band has a
//! fixed height, and the canvas is what is left, so one function can answer "where is the canvas" for the painter, the
//! pointer and any test. Second, it is *data*: [`Chrome`] holds what the bands currently say (menu labels, the tool
//! strip, the layer rows, the properties rows, the sheet tabs, the command text, the status toggles) and the app fills
//! it from the document. The painter never asks the document anything, and a test can assert on the data without a
//! window.
//!
//! It is deliberately not a widget toolkit: no nested layout, no retained tree, no event bubbling. A click maps to one
//! [`Action`] through [`hit`], and the app decides what that action means.

use crate::raster::{Frame, PanelRow};

/// Which workspace the window shows (0.12.1 S8b). The classic workspace — a text menu bar, docked toolbar rows, the
/// command line and the status row — is the SerenityOS window's default; the ribbon (the tabbed tool strip over the
/// drawing) stays one setting away. It is data on [`Chrome`], so the painter and every rectangle function agree on
/// where a band is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presentation {
    /// the tabbed ribbon over the drawing
    #[default]
    Ribbon,
    /// docked toolbar rows (one text menu bar, the commands in rows), with no ribbon band
    Classic,
}

impl Presentation {
    pub fn as_str(self) -> &'static str {
        match self {
            Presentation::Ribbon => "Ribbon",
            Presentation::Classic => "Classic",
        }
    }
    pub fn next(self) -> Presentation {
        match self {
            Presentation::Ribbon => Presentation::Classic,
            Presentation::Classic => Presentation::Ribbon,
        }
    }
}

/// A rectangle in pixels: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(&self) -> i64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i64 {
        self.y + self.h
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (x, y) = (x as i64, y as i64);
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// The band heights. One place to change them: the mockup's numbers, in pixels at the window's own scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub menu_h: i64,
    pub ribbon_h: i64,
    pub tools_h: i64,
    pub left_w: i64,
    pub right_w: i64,
    pub tabs_h: i64,
    pub cmd_h: i64,
    pub status_h: i64,
}

impl Default for Metrics {
    fn default() -> Self {
        // Measured from Richard's mockup (1536x967, a 1408x887 window: see docs/ui-notes.md). The band heights are
        // native pixels - they are the same at any window width - and the docks are the mockup's 275 / 262 px scaled
        // to a 1024-wide window (0.727).
        // Measured from the mockup (1536x967, a 1408x887 window: see docs/ui-notes.md) and, where the mockup's
        // numbers are a text toolbar's, from SerenityOS's own widgets (SER130): a GUI::Toolbar is 24 px, a
        // GUI::Statusbar is fixed at 18 (Statusbar.cpp), a TabBar is 22 (TabWidget.h), a Button is at least 22.
        Metrics { menu_h: 22, ribbon_h: 30, tools_h: 28, left_w: 200, right_w: 190, tabs_h: 22, cmd_h: 26, status_h: 18 }
    }
}

/// Where every band is. The canvas is whatever the bands leave.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub menu: Rect,
    pub ribbon: Rect,
    pub tools: Rect,
    pub left: Rect,
    pub canvas: Rect,
    pub right: Rect,
    pub tabs: Rect,
    pub cmd: Rect,
    pub status: Rect,
}

impl Layout {
    pub fn rect(&self, band: Band) -> Rect {
        match band {
            Band::Menu => self.menu,
            Band::Ribbon => self.ribbon,
            Band::Tools => self.tools,
            Band::Left => self.left,
            Band::Canvas => self.canvas,
            Band::Right => self.right,
            Band::Tabs => self.tabs,
            Band::Cmd => self.cmd,
            Band::Status => self.status,
        }
    }
}

/// The bands, for code that iterates them (tests, and the painter's borders).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Menu,
    Ribbon,
    Tools,
    Left,
    Canvas,
    Right,
    Tabs,
    Cmd,
    Status,
}

/// How many rows `count` toolbar buttons need in a window `width` px wide: as many as fit across, then the next row.
/// The ribbon's single strip is one row whatever the width (the old behaviour); the classic workspace wraps.
pub fn rows_for_tools(count: usize, width: i64) -> usize {
    let per_row = per_row_for_width(width);
    let rows = count.div_ceil(per_row.max(1));
    rows.max(1)
}

/// How many 24 px buttons fit across a window `width` px wide, with the band's and the strip's padding.
pub fn per_row_for_width(width: i64) -> usize {
    let usable = width.saturating_sub(2 * PAD + 1);
    let n = usable / (crate::icons::TOOLBAR_BUTTON + TOOL_GAP);
    usize::try_from(n.max(1)).unwrap_or(1)
}

/// Split a window into bands for the ribbon (the historic layout; [`layout_for`] takes the presentation).
pub fn layout(w: i64, h: i64, m: Metrics) -> Layout {
    layout_for(w, h, m, Presentation::Ribbon, 1)
}

/// Split a window into bands for one presentation. The classic workspace has no ribbon band (height 0, so it draws
/// nothing) and its tools band is `rows` rows of 24 px buttons; the ribbon keeps its one tabbed strip.
pub fn layout_for(w: i64, h: i64, m: Metrics, presentation: Presentation, rows: usize) -> Layout {
    let mut m = m;
    if presentation == Presentation::Classic {
        m.ribbon_h = 0;
        m.tools_h = m.tools_h.saturating_mul(i64::try_from(rows.max(1)).unwrap_or(1));
    }
    let zero = Rect { x: 0, y: 0, w: 0, h: 0 };
    if w < 240 || h < 160 {
        return Layout {
            menu: zero,
            ribbon: zero,
            tools: zero,
            left: zero,
            canvas: Rect { x: 0, y: 0, w: w.max(0), h: h.max(0) },
            right: zero,
            tabs: zero,
            cmd: zero,
            status: zero,
        };
    }
    let menu = Rect { x: 0, y: 0, w, h: m.menu_h };
    let ribbon = Rect { x: 0, y: menu.bottom(), w, h: m.ribbon_h };
    let tools = Rect { x: 0, y: ribbon.bottom(), w, h: m.tools_h };
    let status = Rect { x: 0, y: h - m.status_h, w, h: m.status_h };
    let cmd = Rect { x: 0, y: status.y - m.cmd_h, w, h: m.cmd_h };
    // the sheet tabs sit under the canvas, not under the left dock (the mockup's "Model | Sheet 1 | +" row)
    let tabs = Rect { x: if w >= 240 { m.left_w } else { 0 }, y: cmd.y - m.tabs_h, w: w - m.left_w, h: m.tabs_h };
    let body_top = tools.bottom();
    let body_h = (tabs.y - body_top).max(0);
    // the docks give way before the canvas does: at 900 px wide the canvas keeps at least 45% of the window
    let docks = m.left_w + m.right_w;
    // a narrow window keeps the docks at their *contents'* width and gives the rest to the drawing: 178 px is what the
    // three dock tabs and a layer row need, 148 what the properties table needs now that its widest label is "Weight".
    // (At 640 px the old equal split gave each dock 160 and clipped "SHEET SET".)
    let (left_w, right_w) =
        if docks > w * 52 / 100 { (178.min(m.left_w).max(w / 4), 148.min(m.right_w).max(w / 5)) } else { (m.left_w, m.right_w) };
    let left = Rect { x: 0, y: body_top, w: left_w, h: body_h };
    let right = Rect { x: w - right_w, y: body_top, w: right_w, h: body_h };
    let canvas = Rect { x: left.right(), y: body_top, w: (right.x - left.right()).max(0), h: body_h };
    Layout { menu, ribbon, tools, left, canvas, right, tabs, cmd, status }
}

/// The tool the window last ran, so its box can be drawn checked (the mockup's filled box on "Line").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolState {
    pub active: Option<usize>,
}

/// One button on the ribbon's tool strip: its label and the engine command it runs (empty for a spacer).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolButton {
    pub label: String,
    /// the shortcut the status row shows while the pointer is on the button ("L", "PL", …)
    pub key: String,
    /// the engine command the button sends
    pub command: String,
    /// the icon's name in [`crate::icons`]: a 16x16 drawing in a 24x24 button, SerenityOS's own toolbar size
    pub icon: &'static str,
}

impl ToolButton {
    pub fn new(label: &str, key: &str, command: &str, icon: &'static str) -> ToolButton {
        ToolButton { label: label.to_string(), key: key.to_string(), command: command.to_string(), icon }
    }
}

/// What the bands say. The app fills this from the document and the session; the painter draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chrome {
    pub title: String,
    /// the workspace the window draws (S8b): the classic docked rows, or the ribbon. The app picks it; the painter
    /// takes the bands from it ([`layout_for`]).
    pub presentation: Presentation,
    /// the menu bar, each entry with its drop-down
    pub menus: Vec<Menu>,
    /// the open drop-down, if any (the app owns this: a click on a title opens or closes it)
    pub menu_open: Option<usize>,
    /// the ribbon's tabs, with which one is open
    pub ribbon_tabs: Vec<String>,
    pub ribbon_open: usize,
    pub tools: Vec<ToolButton>,
    /// the left dock's tabs ("Layers", "Blocks", "Sheet set") and the open one
    pub dock_tabs: Vec<String>,
    pub dock_open: usize,
    pub layers: Vec<PanelRow>,
    /// the sheet tabs along the bottom ("Model", "Sheet 1", …) and the open one
    pub sheet_tabs: Vec<String>,
    pub sheet_open: usize,
    /// the drawings open in the window, left to right, and which one is showing (SER124)
    pub docs: Vec<DocTab>,
    pub doc_open: usize,
    /// the right dock's property rows: label, value, and what an edit to it changes (None: read-only)
    pub properties: Vec<PropertyRow>,
    /// the left dock's hint, drawn under the layer list
    pub hint: String,
    /// what the command row shows, and where the caret is
    pub command: String,
    /// what the engine is asking (or last said), shown in the field while nothing is typed
    pub prompt: String,
    /// the status toggles: label and whether they are on
    pub toggles: Vec<(String, bool)>,
    /// the object-snap control's label ("all", "end,mid", "end", "off"), or `None` when the window has no chooser
    pub osnap: Option<String>,
    /// the coordinate read-out at the left of the status row
    pub coordinates: String,
    /// what the pointer is on, said in the status row: a toolbar has no room for a label and this window has no
    /// tooltips, so the row carries it ("Line (L)") - SerenityOS's own toolbars are icon-only too
    pub hover: Option<String>,
    pub version: String,
    /// the welcome panel the mockup shows in the canvas, until it is dismissed
    pub welcome: Option<Welcome>,
    /// the Plot dialog, when it is up
    pub plot: Option<PlotDialog>,
    /// the Settings dialog, when it is up
    pub settings: Option<SettingsDialog>,
    /// the Help panel, when it is up
    pub help: Option<HelpPanel>,
    /// the Quick select dialog, when it is up
    pub qs: Option<QuickSelectDialog>,
    /// the Find and replace dialog, when it is up
    pub find: Option<FindDialog>,
    /// the command line's suggestion list, when it is showing
    pub palette: Option<Palette>,
    /// a question before the window can lose work, when one is up
    pub ask: Option<AskDialog>,
    /// the left dock's action button for the open tab ("New layer", "Edit block", "New sheet"), when the window
    /// offers one; what it does is the open tab's business
    /// the buttons under the dock's tabs, in order: "New layer" on the Layers tab, and Rename/Delete beside it
    pub dock_buttons: Vec<String>,
    /// which tool is checked
    pub tools_active: Option<usize>,
    /// the property row being edited: its index and the text typed into it
    pub edit: Option<(usize, String)>,
}

/// One menu bar entry: its title and the drop-down's items.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub title: String,
    pub items: Vec<MenuItem>,
}

/// One drop-down row. A separator is an item with an empty label and no action.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub label: String,
    /// the keyboard shortcut the row shows on its right
    pub shortcut: String,
    pub action: MenuAction,
}

impl MenuItem {
    pub fn run(label: &str, shortcut: &str, command: &str) -> MenuItem {
        MenuItem { label: label.to_string(), shortcut: shortcut.to_string(), action: MenuAction::Command(command.to_string()) }
    }
    /// Something the window does rather than the engine ("save", "quit", "panel").
    pub fn ui(label: &str, shortcut: &str, id: &str) -> MenuItem {
        MenuItem { label: label.to_string(), shortcut: shortcut.to_string(), action: MenuAction::Ui(id.to_string()) }
    }
    pub fn separator() -> MenuItem {
        MenuItem { label: String::new(), shortcut: String::new(), action: MenuAction::None }
    }
    pub fn is_separator(&self) -> bool {
        matches!(self.action, MenuAction::None) && self.label.is_empty()
    }
}

/// What a drop-down row does when it is clicked.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    /// an engine command line, sent exactly as if it had been typed
    Command(String),
    /// a window action the app resolves ("save", "quit")
    Ui(String),
    None,
}

/// One row of the right dock: what it is called, what it shows, and - for the ones you can change - which property
/// an edit applies to.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyRow {
    pub label: String,
    pub value: String,
    /// "layer", "color", "linetype", "lineweight", ... or `None` for a value that is a measurement, not a setting
    pub key: Option<&'static str>,
    /// the value is drawn on its own line under the label, across the panel (a text's contents)
    pub wide: bool,
}

impl PropertyRow {
    pub fn read(label: &str, value: impl Into<String>) -> PropertyRow {
        PropertyRow { label: label.to_string(), value: value.into(), key: None, wide: false }
    }
    pub fn edit(label: &str, value: impl Into<String>, key: &'static str) -> PropertyRow {
        PropertyRow { label: label.to_string(), value: value.into(), key: Some(key), wide: false }
    }

    /// A row whose value gets the whole panel width, drawn under its label: a text's contents are longer than the
    /// value column a numeric row uses.
    pub fn edit_wide(label: &str, value: impl Into<String>, key: &'static str) -> PropertyRow {
        PropertyRow { label: label.to_string(), value: value.into(), key: Some(key), wide: true }
    }
}

/// The Settings dialog: labelled values, each a row that cycles or steps (the drafting aids and the unit name).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsDialog {
    pub rows: Vec<(String, String)>,
    pub note: String,
}

/// The Help panel: a scrollable list of lines and the buttons that scroll or close it. The list is the engine's
/// command catalogue, so what it shows cannot drift from what the command line accepts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HelpPanel {
    pub title: String,
    pub lines: Vec<String>,
    /// the first visible line
    pub scroll: usize,
    pub note: String,
}

/// The Plot dialog: two choices and the buttons that run or cancel a plot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlotDialog {
    /// "mono" or "color"
    pub ink: String,
    /// pen width in mm, as text so the same value can be edited like a field later
    pub pen: String,
    /// the pens offered, in mm
    pub pens: Vec<String>,
    pub note: String,
    /// what gets plotted: 0 the sheet, 1 the drawing's extents, 2 the view on screen (SER133)
    pub area: usize,
    /// the paper a model area is plotted on (SER137): an index into `papers`
    pub paper: usize,
    /// the papers offered, by their own labels
    pub papers: Vec<String>,
    /// landscape or portrait
    pub portrait: bool,
    /// the scale row (SER141): 0 = fit the area to the page, else an index into `scales`
    pub scale: usize,
    /// "Fit" first, then the engine's own `scale_list` labels ("1:1", "1:2", …)
    pub scales: Vec<String>,
    /// the areas' names, in the dialog's order
    pub areas: Vec<String>,
    /// what the chosen area would put on the page, in page millimetres: the dialog shows it, so a plot cannot surprise
    pub preview: Option<PlotPreview>,
}

/// A page's worth of lines, in sheet millimetres, for the dialog's preview: the same `display_list` the PDF is made
/// from, reduced to segments (`SER133`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlotPreview {
    pub w: f64,
    pub h: f64,
    /// `x0, y0, x1, y1` in millimetres, y up
    pub segs: Vec<[f64; 4]>,
    /// the scale line the dialog shows ("1:50", "fit"), empty when there is nothing to say
    pub scale: String,
}

/// The "Start drawing" panel: a title, a few paragraphs, and two buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct Welcome {
    pub title: String,
    pub lines: Vec<String>,
    /// the button labels, left to right; the last is the default
    pub buttons: Vec<String>,
}

/// Where the welcome panel sits in the canvas (measured: 15 px from the canvas' left, 13 px from its top).
pub fn welcome_rect(l: &Layout) -> Rect {
    Rect { x: l.canvas.x + 15, y: l.canvas.y + 13, w: 319.min(l.canvas.w - 20), h: 260.min(l.canvas.h - 20) }
}

/// The welcome panel's buttons, left to right.
pub fn welcome_button(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let w = &c.welcome.as_ref()?.buttons;
    if i >= w.len() {
        return None;
    }
    let r = welcome_rect(l);
    let bw = (r.w - 24) / w.len().max(1) as i64;
    Some(Rect { x: r.x + 12 + i as i64 * (bw + 6), y: r.bottom() - 36, w: bw - 6, h: 28 })
}

/// A click in the chrome, as something the app can act on.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// a menu bar title (index into `Chrome::menus`): open or close its drop-down
    MenuTitle(usize),
    /// a drop-down row: `(menu, item)`
    MenuItem(usize, usize),
    /// an editable property row (index into `Chrome::properties`)
    Property(usize),
    /// a ribbon tab
    RibbonTab(usize),
    /// a tool button (index into `Chrome::tools`): run its command
    Tool(usize),
    /// a left-dock tab
    DockTab(usize),
    /// a layer row (index into `Chrome::layers`): make it current
    Layer(usize),
    /// one of a layer row's four flag cells (row, cell 0..4 = plot, lock, freeze, on)
    DockCell(usize, usize),
    /// the left dock's action button for the open tab
    /// a button under the dock's tabs: 0 the tab's own action, then Rename and Delete on the Layers tab
    DockButton(usize),
    /// a sheet tab (index into `Chrome::sheet_tabs`): switch space; `sheet_tabs.len()` is the "+" button
    SheetTab(usize),
    /// a document tab: show that drawing
    DocTab(usize),
    /// the close box on a document tab: close that drawing (asking first when it has unsaved changes)
    DocClose(usize),
    /// a status toggle
    Toggle(usize),
    /// the object-snap control: step to the next preset
    Osnap,
    /// the plot button
    Plot,
    /// a click inside the welcome panel, but not on a button
    Welcome,
    /// the Plot dialog itself, but not a row or a button
    PlotDialog,
    /// a row of the Plot dialog: 0 ink, 1 pen
    PlotRow(usize),
    /// a button of the Plot dialog: 0 Plot, 1 Cancel
    PlotButton(usize),
    /// a row of the Settings dialog: step that setting
    SettingsRow(usize),
    /// the Settings dialog's Close button
    SettingsClose,
    /// the Help panel's Close button
    HelpClose,
    /// scroll the Help panel by this many lines (negative is up)
    HelpScroll(i64),
    /// the Help panel itself, but not its buttons
    HelpPanel,
    /// a row of the Quick select dialog (see [`QS_ROWS`]): step its value (row 4 opens the field when it is a text)
    QsRow(usize),
    /// a button of the Quick select dialog: 0 Select, 1 Cancel
    QsButton(usize),
    /// the Quick select dialog itself, but not a row or a button
    QsDialog,
    /// a button of the question dialog: 0 Save, 1 Discard, 2 Cancel (the last one is the default)
    AskButton(usize),
    /// the question itself, but not a button
    Ask,
    /// a row of the suggestion list: complete the command line with it
    PaletteRow(usize),
    /// the suggestion list itself, but not a row
    Palette,
    /// a row of the Find dialog (see [`FIND_ROWS`]): toggle it, or put the keyboard in a text row
    FindRow(usize),
    /// the Find dialog's results list: scroll it
    FindResults,
    /// a button of the Find dialog: 0 Select found, 1 Replace all, 2 Close
    FindButton(usize),
    /// the Find dialog itself, but not a row or a button
    FindDialog,
    /// one of the welcome panel's buttons
    WelcomeButton(usize),
}

/// The chrome's colours, measured off the mockup: a light grey chrome (`#D4D0C8`, the grey the whole mockup uses) on
/// a dark canvas (`#1D232B`), black text, a brown selected row (`#84351A`). The drawing's `Theme` is separate because
/// the canvas is dark while the chrome around it is light - which is what the mockup does and what a dark chrome got
/// wrong.
#[derive(Clone, Copy, Debug)]
pub struct ChromeTheme {
    /// band and dock faces
    pub face: u32,
    /// control faces (buttons, the selected ribbon tab)
    pub raised: u32,
    /// the raised edges: a light top-left, a dark bottom-right
    pub light: u32,
    pub shadow: u32,
    /// field and list interiors
    pub field: u32,
    /// dividers and control borders
    pub line: u32,
    pub ink: u32,
    pub dim: u32,
    /// the selected layer row's fill
    pub selected: u32,
    /// the selected row's text
    pub selected_ink: u32,
}

impl Default for ChromeTheme {
    fn default() -> Self {
        ChromeTheme {
            face: 0x00D4D0C8,
            raised: 0x00F6F5F4,
            light: 0x00FFFFFF,
            shadow: 0x006A6A6A,
            field: 0x00FFFFFF,
            line: 0x00ABABAB,
            ink: 0x00000000,
            dim: 0x004B4744,
            selected: 0x0084351A,
            selected_ink: 0x00FFFFFF,
        }
    }
}

/// The chrome's label size: the mockup's body text is cap 10-11 px, which this 5x7 face reaches at 10 px.
const BODY: f64 = 10.0;
/// The menu bar is measurably larger in the mockup (cap 13 px).
const MENU_TEXT: f64 = 12.0;

const PAD: i64 = 4;
/// The chrome's label size. The mockup's is ~11 px at 1536 wide; at the window sizes this runs in, 9 px fits the same
/// ten menu labels and the same nine tools without overlap, which the first render (11 px) did not.
const TEXT: f64 = BODY;

/// The layer rows' height in the left dock, and where the list starts. Measured: 22 px pitch, first row at 220.
pub fn layer_row_h() -> i64 {
    22
}

fn text_width_at(s: &str, size: f64) -> i64 {
    // the metric of whatever draws it: the OS's font on the target, the bitmap face elsewhere. Same entry point for
    // layout and painting, so a measured string cannot overflow the box it is drawn in.
    crate::text::width(s, size, false).round() as i64
}

fn text_width(s: &str) -> i64 {
    text_width_at(s, TEXT)
}

fn fill(frame: &mut Frame<'_>, r: Rect, rgb: u32) {
    if !r.empty() {
        frame.fill_rect(r.x, r.y, r.w, r.h, rgb);
    }
}

fn border(frame: &mut Frame<'_>, r: Rect, rgb: u32) {
    if !r.empty() {
        frame.stroke_rect(r.x, r.y, r.w, r.h, rgb);
    }
}

/// A control's bevel: a light top-left edge and a dark bottom-right one, the way the mockup's buttons read.
fn bevel(frame: &mut Frame<'_>, r: Rect, ct: &ChromeTheme) {
    if r.empty() {
        return;
    }
    frame.fill_rect(r.x, r.y, r.w, 1, ct.light);
    frame.fill_rect(r.x, r.y, 1, r.h, ct.light);
    frame.fill_rect(r.x, r.bottom() - 1, r.w, 1, ct.shadow);
    frame.fill_rect(r.right() - 1, r.y, 1, r.h, ct.shadow);
}

/// A header or a default button: the mockup's bold, which this face synthesises.
fn label_bold(frame: &mut Frame<'_>, x: i64, y: i64, s: &str, rgb: u32, alpha: u8, bg: u32) {
    label_at(frame, Label { x, y, text: s, rgb, alpha, bg, size: TEXT, bold: true });
}

fn label(frame: &mut Frame<'_>, x: i64, y: i64, s: &str, rgb: u32, alpha: u8, bg: u32) {
    text_at(frame, x, y, s, rgb, alpha, bg);
}

/// Where and how a label is drawn: the position, what it says, its colour over its background, and its size.
struct Label<'a> {
    x: i64,
    y: i64,
    text: &'a str,
    rgb: u32,
    alpha: u8,
    bg: u32,
    size: f64,
    bold: bool,
}

fn label_at(frame: &mut Frame<'_>, l: Label<'_>) {
    let Label { x, y, text: s, rgb, alpha, bg, size, bold } = l;
    // opaque text on a known fill: mix, then draw (Frame::text has no alpha)
    let a = u32::from(alpha);
    let mix = |c: u32| {
        let ch = |sh: u32| {
            let fg = (c >> sh) & 0xFF;
            let back = (bg >> sh) & 0xFF;
            (fg * a + back * (255 - a)) / 255
        };
        (ch(16) << 16) | (ch(8) << 8) | ch(0)
    };
    frame.text_at(x as f64, y as f64, s, mix(rgb), size, bold);
}

/// A label at the body size.
fn text_at(frame: &mut Frame<'_>, x: i64, y: i64, s: &str, rgb: u32, alpha: u8, bg: u32) {
    label_at(frame, Label { x, y, text: s, rgb, alpha, bg, size: TEXT, bold: false });
}

/// A label at the menu size.
fn menu_at(frame: &mut Frame<'_>, x: i64, y: i64, s: &str, rgb: u32, alpha: u8, bg: u32) {
    label_at(frame, Label { x, y, text: s, rgb, alpha, bg, size: MENU_TEXT, bold: false });
}

/// Draw every band. `ct` is the chrome's own palette (light grey, black text); the canvas keeps the drawing's `Theme`
/// (dark), because the mockup puts a light chrome round a dark drawing.
pub fn draw(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let face = ct.face;
    let ink = ct.ink;

    // every band's face
    for band in [Band::Menu, Band::Ribbon, Band::Tools, Band::Left, Band::Right, Band::Tabs, Band::Cmd, Band::Status] {
        fill(frame, l.rect(band), face);
    }

    // menu bar: the mockup's labels are larger than the body text
    let mut x = l.menu.x + PAD;
    for (i, m) in c.menus.iter().enumerate() {
        if c.menu_open == Some(i) {
            // the open menu's title is a pressed box
            let w = menu_title_w(l, &m.title);
            let r = Rect { x, y: l.menu.y, w, h: l.menu.h - 1 };
            fill(frame, r, ct.field);
            label_at(
                frame,
                Label { x: x + PAD, y: l.menu.y + 6, text: &m.title, rgb: ink, alpha: 255, bg: ct.field, size: MENU_TEXT, bold: false },
            );
        } else {
            menu_at(frame, x, l.menu.y + 6, &m.title, ink, 255, face);
        }
        x += menu_title_w(l, &m.title);
    }
    // the title is drawn only when the window has room for it after the menus: at 640 px it would sit on HELP
    if title_shown(l, c) {
        let tw = text_width_at(&c.title, MENU_TEXT);
        menu_at(frame, l.menu.right() - tw - PAD, l.menu.y + 6, &c.title, ct.dim, 255, face);
    }
    frame.put_run(l.menu.x, l.menu.bottom() - 1, l.menu.w, ct.line);

    // ribbon tabs: the open one is a raised box with its lower edge missing, as in the mockup. The classic workspace
    // has no ribbon band (height 0) and draws none of this - it would otherwise paint over the docked rows below.
    if l.ribbon.h > 0 {
        let mut x = l.ribbon.x + PAD;
        for (i, tab) in c.ribbon_tabs.iter().enumerate() {
            let w = text_width(tab) + PAD * 4;
            if i == c.ribbon_open {
                let r = Rect { x, y: l.ribbon.y + 2, w, h: l.ribbon.h - 2 };
                fill(frame, r, ct.raised);
                bevel(frame, r, ct);
                label(frame, x + PAD * 2, l.ribbon.y + 8, tab, ink, 255, ct.raised);
            } else {
                label(frame, x + PAD * 2, l.ribbon.y + 8, tab, ct.dim, 255, face);
            }
            x += w;
        }
        // the mockup's right-aligned "Command: LINE"
        if let Some(last) = c.command.split_whitespace().last().filter(|_| !c.command.is_empty()) {
            let text = format!("Command: {last}");
            let tw = text_width(&text);
            if l.ribbon.right() - tw - PAD > x {
                label(frame, l.ribbon.right() - tw - PAD, l.ribbon.y + 8, &text, ink, 255, face);
            }
        }
        frame.put_run(l.ribbon.x, l.ribbon.bottom() - 1, l.ribbon.w, ct.line);
    }

    // the tool strip: SerenityOS's toolbar, a 24x24 button per tool with its 16x16 icon centred and nothing else -
    // the label and the shortcut belong in the status row while the pointer is on the button (there are no tooltips
    // in this window, and a toolbar of words is not what the system looks like). The classic workspace wraps its
    // rows; the ribbon keeps the one strip, both through `tool_rect` so a click and this loop cannot disagree.
    for i in 0..c.tools.len() {
        let Some(r) = tool_rect(l, c, i) else { break };
        let Some(tool) = c.tools.get(i) else { break };
        let on = c.tools_active == Some(i);
        fill(frame, r, if on { ct.selected } else { ct.raised });
        bevel(frame, r, ct);
        crate::icons::paint_centred(frame, r, tool.icon, if on { ct.selected_ink } else { ink });
    }
    frame.put_run(l.tools.x, l.tools.bottom() - 1, l.tools.w, ct.line);

    // left dock: tabs, New layer, the layer list, the hint. A collapsed dock is a dock of width zero and draws nothing
    // at all - the first version still painted its tabs and rows over the drawing that had taken its place (SER134)
    if l.left.w > 0 {
        draw_left_dock(frame, l, c, ct);
    }
    frame.fill_rect(l.left.right() - 1, l.left.y, 1, l.left.h, ct.line);

    // right dock: the properties table, then the plot section
    let mut y = l.right.y + PAD + 2;
    label_bold(frame, l.right.x + PAD * 2, y, "Properties", ink, 255, face);
    y += 14;
    let rows_h: i64 = c.properties.iter().map(|r| if r.wide { 28 } else { 16 }).sum();
    let table = Rect { x: l.right.x + PAD, y, w: l.right.w - PAD * 2, h: rows_h + 16 + 8 };
    fill(frame, table, ct.field);
    border(frame, table, ct.shadow);
    // the value column starts after the widest label, not at half the panel: "Lineweight" is wider than half of a
    // 190 px dock in this face, and the value was drawn over it (seen in the attribute screenshot)
    let label_w = c.properties.iter().map(|r| text_width(&r.label)).max().unwrap_or(60);
    let value_x = table.x + (label_w + 16).min(table.w * 2 / 3);
    let mut row_y = table.y + 3;
    for (i, row) in c.properties.iter().enumerate() {
        if row_y > table.bottom() - 12 {
            break;
        }
        // the label strip, then the value column (measured: label at +7, value at +105 from the field's left)
        label(frame, table.x + 5, row_y, &row.label, ct.dim, 255, ct.field);
        let shown = match &c.edit {
            // the row being edited shows the buffer and a caret, in place
            Some((r, buf)) if *r == i => format!("{buf}_"),
            _ => row.value.clone(),
        };
        let (vx, vy) = if row.wide { (table.x + 5, row_y + 12) } else { (value_x, row_y) };
        // a wide value is cut to the panel: the field cannot scroll yet, and running over the edge hides the label
        let shown = if row.wide {
            let fits = (table.w - 12) as f64 / (text_width_at("x", TEXT).max(1) as f64);
            if shown.chars().count() as f64 > fits { shown.chars().take(fits.max(1.0) as usize).collect::<String>() } else { shown }
        } else {
            shown
        };
        label(frame, vx, vy, &shown, ink, 255, ct.field);
        if row.key.is_some() {
            // an editable value is underlined, the only affordance this face has for "you can change this"
            let w = text_width_at(&shown, TEXT).max(20);
            frame.fill_rect(vx, vy + 11, w, 1, ct.line);
        }
        row_y += if row.wide { 28 } else { 16 };
    }
    // the properties table, then the plot section
    let _ = ();

    // the plot section, pinned to the dock's bottom as the mockup has it
    let plot = Rect { x: l.right.x + PAD, y: l.right.bottom() - 44, w: l.right.w - PAD * 2, h: 28 };
    fill(frame, plot, ct.raised);
    border(frame, plot, ct.shadow);
    border(frame, Rect { x: plot.x + 1, y: plot.y + 1, w: plot.w - 2, h: plot.h - 2 }, ct.light);
    label_bold(frame, plot.x + PAD * 2, plot.y + 8, "Download PDF", ink, 255, ct.raised);
    label_bold(frame, l.right.x + PAD * 2, plot.y - 26, "Plot to PDF", ink, 255, face);
    frame.fill_rect(l.right.x, l.right.y, 1, l.right.h, ct.line);

    // the drawings open in the window, then the sheets of the open one: two groups in one band, with a rule
    // between them (the band only shows the drawings when there are two or more)
    if c.docs.len() >= 2 {
        for i in 0..c.docs.len() {
            let Some(r) = doc_tab_rect(l, c, i) else { break };
            let Some(d) = c.docs.get(i) else { break };
            let open = i == c.doc_open;
            let bg = if open { ct.raised } else { face };
            fill(frame, r, bg);
            bevel(frame, r, ct);
            let name = if d.dirty { format!("{} ●", d.title) } else { d.title.clone() };
            label(frame, r.x + PAD * 2, r.y + 5, &name, if open { ink } else { ct.dim }, 255, bg);
            if let Some(x) = doc_close_rect(l, c, i) {
                label(frame, x.x + 2, x.y + 1, "x", ct.dim, 255, bg);
            }
        }
        let sep = sheet_tabs_x(l, c) - 5;
        frame.fill_rect(sep, l.tabs.y + 4, 1, l.tabs.h - 9, ct.line);
    }
    // the sheet tabs under the canvas
    let mut x = sheet_tabs_x(l, c);
    for (i, tab) in c.sheet_tabs.iter().enumerate() {
        let w = text_width(tab) + PAD * 4;
        let r = Rect { x, y: l.tabs.y + 1, w, h: l.tabs.h - 2 };
        let bg = if i == c.sheet_open { ct.raised } else { face };
        fill(frame, r, bg);
        bevel(frame, r, ct);
        label(frame, r.x + PAD * 2, r.y + 5, tab, if i == c.sheet_open { ink } else { ct.dim }, 255, bg);
        x += w;
    }
    label(frame, x + PAD, l.tabs.y + 5, "+", ink, 255, face);
    frame.put_run(l.tabs.x, l.tabs.bottom() - 1, l.tabs.w, ct.line);

    // the command row: a label and a sunken white field
    label(frame, l.cmd.x + PAD * 2, l.cmd.y + 11, "Command:", ink, 255, face);
    let field = command_field_rect(l);
    fill(frame, field, ct.field);
    border(frame, field, ct.shadow);
    // typed text in ink; the engine's own line dimmed underneath when the field is empty, so a prompt is never hidden
    if c.command.is_empty() {
        let shown = if c.prompt.len() > 64 { format!("{}...", &c.prompt[..61]) } else { c.prompt.clone() };
        label(frame, field.x + PAD, field.y + 5, &shown, ct.dim, 255, ct.field);
    } else {
        label(frame, field.x + PAD, field.y + 5, &c.command, ink, 255, ct.field);
    }
    let caret_x = field.x + PAD + text_width(&c.command) + 1;
    if caret_x < field.right() - PAD {
        frame.fill_rect(caret_x, field.y + 3, 1, field.h - 6, ct.shadow);
    }
    frame.put_run(l.cmd.x, l.cmd.bottom() - 1, l.cmd.w, ct.line);

    // the status row: coordinates, the toggles (on = a white box, as the mockup draws them), the version
    let left = match &c.hover {
        Some(what) => what.as_str(),
        None => c.coordinates.as_str(),
    };
    label(frame, l.status.x + PAD * 2, l.status.y + 7, left, ink, 255, face);
    let mut x = l.status.x + PAD * 2 + text_width(left) + PAD * 3;
    // the version is the first thing the row gives up on a narrow window, then any control that would run into it
    let version_w = text_width(&c.version) + PAD * 4;
    let limit = |x: i64| l.status.right() - PAD - if l.status.right() - x > version_w { version_w } else { 0 };
    // each control is a tick cell and a label: filled cell = on, hollow = off, and the label never moves (SER144)
    for (name, on) in &c.toggles {
        let w = TOGGLE_CELL + TOGGLE_GAP + text_width(name);
        if x + w > limit(x) {
            break;
        }
        let cell = Rect { x, y: l.status.y + 6, w: TOGGLE_CELL, h: TOGGLE_CELL };
        if *on {
            fill(frame, cell, ink);
        } else {
            border(frame, cell, ct.shadow);
        }
        label(frame, toggle_label_x(x), l.status.y + 4, name, ink, 255, face);
        x += w + PAD * 3;
    }
    if let Some(osnap) = &c.osnap {
        let name = format!("OSNAP {osnap}");
        let w = TOGGLE_CELL + TOGGLE_GAP + text_width(&name);
        if x + w <= limit(x) {
            // the same shape as a toggle: a filled cell, because object snap is on - the label says which preset
            let cell = Rect { x, y: l.status.y + 6, w: TOGGLE_CELL, h: TOGGLE_CELL };
            fill(frame, cell, ink);
            label(frame, toggle_label_x(x), l.status.y + 4, &name, ink, 255, face);
            x += w;
        }
    }
    // the version keeps the right-hand end, and is dropped when the row has already used its width
    let w = text_width(&c.version);
    if !c.version.is_empty() && x + 8 + w + PAD * 2 <= l.status.right() {
        label(frame, l.status.right() - w - PAD * 2, l.status.y + 7, &c.version, ct.dim, 255, face);
    }
}

/// The open menu's drop-down, drawn after everything else: a menu is a popup over the drawing *and* over the welcome
/// panel (drawing it with the bands put the panel's text through the rows).
pub fn draw_menu(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let ink = ct.ink;
    if let Some(open) = c.menu_open
        && let Some(menu) = c.menus.get(open)
        && let Some(r) = menu_dropdown_rect(l, c, open)
    {
        fill(frame, r, ct.field);
        border(frame, r, ct.shadow);
        for (i, item) in menu.items.iter().enumerate() {
            let Some(row) = menu_item_rect(l, c, open, i) else { continue };
            if item.is_separator() {
                frame.put_run(row.x + PAD, row.y + row.h / 2, row.w - PAD * 2, ct.line);
                continue;
            }
            label(frame, row.x + PAD, row.y + 4, &item.label, ink, 255, ct.field);
            let sw = text_width(&item.shortcut);
            label(frame, row.right() - PAD - sw, row.y + 4, &item.shortcut, ct.dim, 255, ct.field);
        }
    }
}

/// Where the Plot dialog sits: centred over the canvas, like the mockup's panels.
pub fn plot_dialog_rect(l: &Layout) -> Rect {
    // wide and tall enough for five rows (ink, pen, area, paper, orientation), a paper-proportioned preview and its
    // scale line (SER133, SER137)
    let w = 300.min(l.canvas.w - 20);
    let h = 366.min(l.canvas.h - 20);
    Rect { x: l.canvas.x + (l.canvas.w - w) / 2, y: l.canvas.y + (l.canvas.h - h) / 2, w, h }
}

/// The rows of the Plot dialog: 0 ink, 1 pen, 2 area, 3 paper, 4 orientation, 5 scale.
pub fn plot_row_rect(l: &Layout, i: usize) -> Rect {
    let r = plot_dialog_rect(l);
    Rect { x: r.x + 12, y: r.y + 30 + i as i64 * 22, w: r.w - 24, h: 20 }
}

/// The box the preview is drawn in: a page's proportions, between the rows and the buttons.
pub fn plot_preview_rect(l: &Layout) -> Rect {
    let r = plot_dialog_rect(l);
    let top = r.y + 30 + 6 * 22 + 6;
    let bottom = r.bottom() - 32 - 20;
    let h = (bottom - top).max(20);
    let w = ((h as f64 * 1.414) as i64).min(r.w - 24);
    Rect { x: r.x + (r.w - w) / 2, y: top, w, h }
}

/// The Plot dialog's two buttons: 0 Plot, 1 Cancel.
pub fn plot_button_rect(l: &Layout, i: usize) -> Rect {
    let r = plot_dialog_rect(l);
    let w = (r.w - 36) / 2;
    Rect { x: r.x + 12 + i as i64 * (w + 12), y: r.bottom() - 32, w, h: 22 }
}

/// Where the Settings dialog sits: as tall as its rows need.
pub fn settings_dialog_rect(l: &Layout, c: &Chrome) -> Rect {
    let rows = c.settings.as_ref().map_or(3, |s| s.rows.len()) as i64;
    let w = 300.min(l.canvas.w - 20);
    let h = (48 + rows * 22 + 40).min(l.canvas.h - 20);
    Rect { x: l.canvas.x + (l.canvas.w - w) / 2, y: l.canvas.y + (l.canvas.h - h) / 2, w, h }
}

/// Row `i` of the Settings dialog: the whole row is clickable.
pub fn settings_row_rect(l: &Layout, c: &Chrome, i: usize) -> Rect {
    let r = settings_dialog_rect(l, c);
    Rect { x: r.x + 12, y: r.y + 30 + i as i64 * 22, w: r.w - 24, h: 20 }
}

/// The Settings dialog's Close button.
pub fn settings_close_rect(l: &Layout, c: &Chrome) -> Rect {
    let r = settings_dialog_rect(l, c);
    Rect { x: r.x + 12, y: r.bottom() - 32, w: r.w - 24, h: 22 }
}

/// The Settings dialog, drawn over everything below it.
pub fn draw_settings_dialog(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(d) = &c.settings else { return };
    let r = settings_dialog_rect(l, c);
    fill(frame, r, ct.face);
    border(frame, r, ct.shadow);
    let head = Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: 22 };
    fill(frame, head, ct.selected);
    label(frame, head.x + PAD, head.y + 5, "Settings", ct.selected_ink, 255, ct.selected);
    for (i, (name, value)) in d.rows.iter().enumerate() {
        let row = settings_row_rect(l, c, i);
        label(frame, row.x, row.y + 4, name, ct.dim, 255, ct.face);
        let field = Rect { x: row.x + 110, y: row.y, w: row.w - 110, h: row.h };
        fill(frame, field, ct.field);
        border(frame, field, ct.shadow);
        label(frame, field.x + PAD, field.y + 4, value, ct.ink, 255, ct.field);
    }
    if !d.note.is_empty() {
        label(frame, r.x + 12, settings_close_rect(l, c).y - 14, &d.note, ct.dim, 255, ct.face);
    }
    let b = settings_close_rect(l, c);
    fill(frame, b, ct.raised);
    bevel(frame, b, ct);
    label(frame, b.x + PAD, b.y + 5, "Close", ct.ink, 255, ct.raised);
}

/// Where the Help panel sits: a tall centred panel, because the command list is long.
pub fn help_panel_rect(l: &Layout) -> Rect {
    let w = 560.min(l.canvas.w - 40);
    let h = 380.min(l.canvas.h - 40);
    Rect { x: l.canvas.x + (l.canvas.w - w) / 2, y: l.canvas.y + (l.canvas.h - h) / 2, w, h }
}

/// The line pitch of the Help panel's list.
pub const HELP_LINE_H: i64 = 14;

/// How many lines of the list fit in the panel.
pub fn help_rows(l: &Layout) -> usize {
    let r = help_panel_rect(l);
    let body = (r.h - 30 - 34 - 16).max(HELP_LINE_H);
    usize::try_from(body / HELP_LINE_H).unwrap_or(1)
}

/// Line `i` of the list (0 is the first *visible* line, not the first in `lines`).
pub fn help_row_rect(l: &Layout, i: usize) -> Rect {
    let r = help_panel_rect(l);
    Rect { x: r.x + 12, y: r.y + 30 + i as i64 * HELP_LINE_H, w: r.w - 24, h: HELP_LINE_H }
}

/// The Help panel's Close button.
pub fn help_close_rect(l: &Layout) -> Rect {
    let r = help_panel_rect(l);
    Rect { x: r.x + 12, y: r.bottom() - 30, w: r.w - 24 - 2 * 28, h: 22 }
}

/// The Help panel's scroll buttons: `up` is the one that goes back a page.
pub fn help_scroll_rect(l: &Layout, up: bool) -> Rect {
    let r = help_panel_rect(l);
    let x = r.right() - 12 - 24 - if up { 26 } else { 0 };
    Rect { x, y: r.bottom() - 30, w: 24, h: 22 }
}

/// The Help panel, drawn over the drawing like the other modals.
pub fn draw_help_panel(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(h) = &c.help else { return };
    let r = help_panel_rect(l);
    fill(frame, r, ct.face);
    border(frame, r, ct.shadow);
    let head = Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: 22 };
    fill(frame, head, ct.selected);
    label(frame, head.x + PAD, head.y + 5, &h.title, ct.selected_ink, 255, ct.selected);
    let rows = help_rows(l);
    for i in 0..rows {
        let Some(line) = h.lines.get(h.scroll + i) else { break };
        let row = help_row_rect(l, i);
        // a zebra keeps a long list readable without a grid
        if i % 2 == 1 {
            fill(frame, row, ct.raised);
        }
        label(frame, row.x, row.y + 3, line, ct.ink, 255, if i % 2 == 1 { ct.raised } else { ct.face });
    }
    let more = h.lines.len().saturating_sub(h.scroll + rows);
    let note = if more > 0 { format!("{} more · {}", more, h.note) } else { h.note.clone() };
    label(frame, r.x + 12, r.bottom() - 46, &note, ct.dim, 255, ct.face);
    let b = help_close_rect(l);
    fill(frame, b, ct.raised);
    bevel(frame, b, ct);
    label(frame, b.x + PAD, b.y + 5, "Close", ct.ink, 255, ct.raised);
    for (i, up) in [(0, true), (1, false)] {
        let _ = i;
        let s = help_scroll_rect(l, up);
        let live = if up { h.scroll > 0 } else { more > 0 };
        fill(frame, s, if live { ct.raised } else { ct.face });
        if live {
            bevel(frame, s, ct);
        }
        // a triangle, drawn from its rows so it needs no glyph in the face
        let cx = s.x + s.w / 2;
        let cy = s.y + s.h / 2;
        for k in 0..4i64 {
            let half = k;
            let y = if up { cy - 4 + k } else { cy + 4 - k };
            frame.fill_rect(cx - half, y, half * 2 + 1, 1, if live { ct.ink } else { ct.dim });
        }
    }
}

/// Quick select: the rows the dialog shows, in order. The values come from `cc_engine::cmd::qselect` (the object
/// types present, each type's properties, the values a choice property has), so the dialog cannot offer a rule the
/// engine cannot run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickSelectDialog {
    /// "Entire drawing (this tab)" or "Current selection"
    pub apply: String,
    /// the object type: "Any (12)", "Line (3)", …
    pub typ: String,
    pub prop: String,
    pub op: String,
    /// the value: a typed string, or the label of a listed one (a colour, a block name, …)
    pub value: String,
    /// the value is a text field (true) or a list a click steps through (false)
    pub value_is_text: bool,
    /// "Include in new selection" / "Exclude from new selection"
    pub how: String,
    /// "Append to current selection": "Yes" / "No"
    pub append: String,
    /// "{n} of {total}"
    pub count: String,
    /// the line under the rows (what a click does, or why Select is disabled)
    pub note: String,
    /// the value field has the keyboard: what is typed goes into it
    pub editing: bool,
}

/// Find and replace: the fields, and the hits the current settings find.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FindDialog {
    pub what: String,
    pub with: String,
    /// "Match case", "Whole words only", "Use wildcards"
    pub case: String,
    pub whole: String,
    pub wild: String,
    /// "Look in": Text, Attribute values, Dimension text
    pub kinds: [String; 3],
    /// "Only in the selected objects", when there is a selection
    pub scope: String,
    /// one line per hit, ready to draw
    pub results: Vec<String>,
    pub scroll: usize,
    /// "{n} found"
    pub count: String,
    pub note: String,
    /// which text row has the keyboard: 0 What, 1 With
    pub field: Option<usize>,
}

/// A question the window asks before it can lose work (`SER123`): a title, a sentence or two, and its buttons. The
/// last button is the safe one - Enter takes it, so a stray Return cannot throw a drawing away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AskDialog {
    pub title: String,
    pub lines: Vec<String>,
    /// the buttons, left to right; the last is the default
    pub buttons: Vec<String>,
}

/// Where the question sits: a narrow box in the middle of the drawing.
pub fn ask_dialog_rect(l: &Layout) -> Rect {
    let w = 380.min(l.canvas.w - 40);
    let h = 120.min(l.canvas.h - 40);
    Rect { x: l.canvas.x + (l.canvas.w - w) / 2, y: l.canvas.y + (l.canvas.h - h) / 2, w, h }
}

/// Button `i` of the question, left to right.
pub fn ask_button_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let n = c.ask.as_ref()?.buttons.len().max(1) as i64;
    let r = ask_dialog_rect(l);
    let bw = (r.w - 20 - (n - 1) * 6) / n;
    Some(Rect { x: r.x + 10 + i as i64 * (bw + 6), y: r.bottom() - 34, w: bw, h: 24 })
}

/// The question, drawn over everything below it.
pub fn draw_ask_dialog(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(a) = &c.ask else { return };
    let r = ask_dialog_rect(l);
    dialog_frame(frame, r, &a.title, ct);
    for (i, line) in a.lines.iter().enumerate() {
        label(frame, r.x + 12, r.y + 30 + i as i64 * 14, line, ct.ink, 255, ct.face);
    }
    for i in 0..a.buttons.len() {
        let Some(b) = ask_button_rect(l, c, i) else { break };
        // the default (the last) is the raised one: it is what Enter takes
        let default = i + 1 == a.buttons.len();
        fill(frame, b, if default { ct.raised } else { ct.face });
        bevel(frame, b, ct);
        let text = a.buttons.get(i).map(String::as_str).unwrap_or("");
        label(frame, b.x + PAD + 2, b.y + 6, text, ct.ink, 255, if default { ct.raised } else { ct.face });
    }
}

/// The command line's suggestion list (`SER122`): the commands a typed prefix could mean, best first, from
/// `cc_engine::cmd::suggest`. It is a popup over the drawing, anchored above the command field.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Palette {
    /// one line per suggestion, already formatted ("LINE          L")
    pub items: Vec<String>,
    /// the highlighted row
    pub sel: usize,
    /// the first visible row, so the highlight stays in the list when it is longer than the popup
    pub scroll: usize,
    /// the line under the list
    pub note: String,
}

/// How tall one suggestion is.
pub const PALETTE_ROW_H: i64 = 13;

/// The most suggestions the popup ever shows; the rest are still reachable by typing more.
pub const PALETTE_MAX_ROWS: usize = 10;

/// How many rows the popup shows for this list.
pub fn palette_rows(c: &Chrome) -> usize {
    c.palette.as_ref().map_or(0, |p| p.items.len().min(PALETTE_MAX_ROWS))
}

/// One open drawing's tab: what it is called, and whether it has unsaved changes (`SER124`).
#[derive(Clone, Debug, PartialEq)]
pub struct DocTab {
    pub title: String,
    pub dirty: bool,
}

/// How wide the close box on a document tab is, and the gap between tabs.
pub const DOC_TAB_CLOSE_W: i64 = 12;

/// The width the document tabs take at the left of the tabs band, zero when there is only one drawing (the band then
/// looks exactly as it did before this existed, which the sheet-tab geometry relies on).
pub fn docs_width(c: &Chrome) -> i64 {
    if c.docs.len() < 2 {
        return 0;
    }
    let tabs: i64 = c.docs.iter().map(doc_tab_width).sum();
    // the separator between the drawings and the sheets of the open one
    tabs + 8
}

/// How wide one document tab is: its name, its unsaved dot, its close box, and the padding.
fn doc_tab_width(d: &DocTab) -> i64 {
    let name = if d.dirty { format!("{} ●", d.title) } else { d.title.clone() };
    text_width(&name) + PAD * 4 + DOC_TAB_CLOSE_W
}

/// Document tab `i`, from the left of the tabs band. `None` when only one drawing is open.
pub fn doc_tab_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    if c.docs.len() < 2 || i >= c.docs.len() {
        return None;
    }
    let mut x = l.tabs.x + PAD;
    for (k, d) in c.docs.iter().enumerate() {
        let w = doc_tab_width(d);
        if k == i {
            return Some(Rect { x, y: l.tabs.y + 1, w, h: l.tabs.h - 2 });
        }
        x += w;
    }
    None
}

/// The close box inside document tab `i`.
pub fn doc_close_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let r = doc_tab_rect(l, c, i)?;
    Some(Rect { x: r.right() - DOC_TAB_CLOSE_W - 2, y: r.y + 3, w: DOC_TAB_CLOSE_W, h: r.h - 6 })
}

/// Where the sheet tabs of the open drawing start: after the document tabs when there are two or more drawings.
pub fn sheet_tabs_x(l: &Layout, c: &Chrome) -> i64 {
    l.tabs.x + PAD + docs_width(c)
}

/// The command row's white field: the label, then the field the typing goes in. One place, because the suggestion
/// list sits exactly on top of it.
pub fn command_field_rect(l: &Layout) -> Rect {
    let label_w = text_width("Command:");
    Rect { x: l.cmd.x + PAD * 2 + label_w + PAD * 2, y: l.cmd.y + 5, w: l.cmd.w - (PAD * 4 + label_w + PAD * 2), h: l.cmd.h - 11 }
}

/// Where the suggestion list sits: on the command field's own left edge and as wide as it (a popup that does not line
/// up with the field that owns it reads as detached), above the sheet tabs - covering those would hide which space the
/// command is about to run in - and inside the window.
pub fn palette_rect(l: &Layout, c: &Chrome) -> Option<Rect> {
    let rows = palette_rows(c);
    if rows == 0 {
        return None;
    }
    let f = command_field_rect(l);
    let w = f.w.clamp(1, 460);
    let h = rows as i64 * PALETTE_ROW_H + 20;
    let bottom = l.tabs.y.min(l.canvas.bottom());
    let x = f.x.min(l.cmd.right() - w).max(0);
    let y = (bottom - h - 2).max(l.canvas.y);
    Some(Rect { x, y, w, h })
}

/// Suggestion `i`'s row (0 is the first *visible* row).
pub fn palette_row_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let r = palette_rect(l, c)?;
    Some(Rect { x: r.x + 1, y: r.y + 1 + i as i64 * PALETTE_ROW_H, w: r.w - 2, h: PALETTE_ROW_H })
}

/// The Quick select dialog's rows, in order.
pub const QS_ROWS: [&str; 7] = ["Apply to", "Object type", "Property", "Operator", "Value", "How to apply", "Append to selection"];

/// The Find dialog's rows above the results list.
pub const FIND_ROWS: [&str; 9] =
    ["Find", "Replace with", "Match case", "Whole words only", "Use wildcards", "Text", "Attribute values", "Dimension text", "Look in"];

/// How tall one dialog row is.
pub const DLG_ROW_H: i64 = 22;

/// Where the Quick select dialog sits: a compact centred form, like the Settings dialog.
pub fn qs_dialog_rect(l: &Layout) -> Rect {
    let w = 460.min(l.canvas.w - 40);
    let h = (30 + QS_ROWS.len() as i64 * DLG_ROW_H + 58).min(l.canvas.h - 40);
    Rect { x: l.canvas.x + (l.canvas.w - w) / 2, y: l.canvas.y + (l.canvas.h - h) / 2, w, h }
}

/// Row `i` of the Quick select dialog (a whole row is the control: clicking it steps its value).
pub fn qs_row_rect(l: &Layout, i: usize) -> Rect {
    let r = qs_dialog_rect(l);
    Rect { x: r.x + 8, y: r.y + 28 + i as i64 * DLG_ROW_H, w: r.w - 16, h: DLG_ROW_H }
}

/// The column the values start at, so the labels line up and a value never runs into its label.
pub fn dlg_value_x(r: Rect) -> i64 {
    r.x + 138
}

/// A button of the Quick select dialog: 0 Select, 1 Cancel.
pub fn qs_button_rect(l: &Layout, i: usize) -> Rect {
    let r = qs_dialog_rect(l);
    let w = 84;
    Rect { x: r.right() - 10 - (2 - i as i64) * (w + 6), y: r.bottom() - 30, w, h: 22 }
}

/// Where the Quick select dialog's "{n} of {total}" line goes.
pub fn qs_count_rect(l: &Layout) -> Rect {
    let r = qs_dialog_rect(l);
    Rect { x: r.x + 10, y: r.bottom() - 52, w: r.w - 20, h: 16 }
}

/// Where the Find dialog sits: taller, because it lists the hits.
pub fn find_dialog_rect(l: &Layout) -> Rect {
    let w = 480.min(l.canvas.w - 40);
    let h = (30 + FIND_ROWS.len() as i64 * DLG_ROW_H + 130).min(l.canvas.h - 40);
    Rect { x: l.canvas.x + (l.canvas.w - w) / 2, y: l.canvas.y + (l.canvas.h - h) / 2, w, h }
}

/// Row `i` of the Find dialog.
pub fn find_row_rect(l: &Layout, i: usize) -> Rect {
    let r = find_dialog_rect(l);
    Rect { x: r.x + 8, y: r.y + 28 + i as i64 * DLG_ROW_H, w: r.w - 16, h: DLG_ROW_H }
}

/// The hits list's box.
pub fn find_results_rect(l: &Layout) -> Rect {
    let r = find_dialog_rect(l);
    let top = find_row_rect(l, FIND_ROWS.len() - 1).bottom() + 4;
    Rect { x: r.x + 8, y: top, w: r.w - 16, h: (r.bottom() - 34 - top).max(15) }
}

/// Line pitch of the hits list.
pub const FIND_LINE_H: i64 = 12;

/// How many hits fit in the box.
pub fn find_result_rows(l: &Layout) -> usize {
    usize::try_from(find_results_rect(l).h / FIND_LINE_H).unwrap_or(1).max(1)
}

/// Hit `i` of the results list (0 is the first *visible* line).
pub fn find_result_row_rect(l: &Layout, i: usize) -> Rect {
    let r = find_results_rect(l);
    Rect { x: r.x, y: r.y + i as i64 * FIND_LINE_H, w: r.w, h: FIND_LINE_H }
}

/// A button of the Find dialog: 0 Select found, 1 Replace all, 2 Close.
pub fn find_button_rect(l: &Layout, i: usize) -> Rect {
    let r = find_dialog_rect(l);
    let w = 92;
    Rect { x: r.right() - 10 - (3 - i as i64) * (w + 6), y: r.bottom() - 28, w, h: 20 }
}

/// A dialog's title bar text and its box: the frame every modal here shares.
fn dialog_frame(frame: &mut Frame<'_>, r: Rect, title: &str, ct: &ChromeTheme) {
    fill(frame, r, ct.face);
    border(frame, r, ct.shadow);
    let head = Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: 22 };
    fill(frame, head, ct.selected);
    label(frame, head.x + PAD, head.y + 5, title, ct.selected_ink, 255, ct.selected);
}

/// One label/value row of a dialog. `value` is drawn in the value column; `live` says it is a control (ink) rather
/// than a read-out (dim), and `field` underlines an editable one, the only affordance this face has for "type here".
fn dialog_row(frame: &mut Frame<'_>, row: Rect, label_text: &str, value: &str, live: bool, field: bool, ct: &ChromeTheme) {
    let ink = if live { ct.ink } else { ct.dim };
    label(frame, row.x + 6, row.y + 6, label_text, ct.ink, 255, ct.face);
    let vx = dlg_value_x(row);
    if field {
        let f = Rect { x: vx - 3, y: row.y + 2, w: row.w - (vx - row.x) + 1, h: row.h - 4 };
        fill(frame, f, 0x00FFFFFF);
        border(frame, f, ct.shadow);
    }
    label(frame, vx, row.y + 6, value, ink, 255, if field { 0x00FFFFFF } else { ct.face });
}

/// The suggestion list: a raised popup above the command field, its highlighted row in the accent colour.
pub fn draw_palette(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(p) = &c.palette else { return };
    let Some(r) = palette_rect(l, c) else { return };
    fill(frame, r, ct.face);
    bevel(frame, r, ct);
    let rows = palette_rows(c);
    for i in 0..rows {
        let Some(row) = palette_row_rect(l, c, i) else { break };
        let Some(text) = p.items.get(p.scroll + i) else { break };
        let picked = p.scroll + i == p.sel;
        if picked {
            fill(frame, row, ct.selected);
        } else if i % 2 == 1 {
            fill(frame, row, ct.raised);
        }
        let bg = if picked {
            ct.selected
        } else if i % 2 == 1 {
            ct.raised
        } else {
            ct.face
        };
        label(frame, row.x + PAD, row.y + 2, text, if picked { ct.selected_ink } else { ct.ink }, 255, bg);
    }
    let note = Rect { x: r.x + PAD, y: r.bottom() - 16, w: r.w - PAD * 2, h: 13 };
    label(frame, note.x, note.y, &p.note, ct.dim, 255, ct.face);
}

/// The Quick select dialog, drawn over everything below it.
pub fn draw_qs_dialog(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(q) = &c.qs else { return };
    dialog_frame(frame, qs_dialog_rect(l), "Quick select", ct);
    let values = [&q.apply, &q.typ, &q.prop, &q.op, &q.value, &q.how, &q.append];
    for (i, name) in QS_ROWS.iter().enumerate() {
        let row = qs_row_rect(l, i);
        let is_value_row = i == 4;
        let field = is_value_row && q.value_is_text && q.editing;
        // "Select all" has no value: that row reads as a note, not as a control
        let live = !(is_value_row && q.op == "Select all");
        dialog_row(frame, row, name, values.get(i).map_or("", |v| v.as_str()), live, field, ct);
        if field {
            // the caret, after what is typed
            let x = dlg_value_x(row) + text_width(&q.value) + 1;
            frame.fill_rect(x, row.y + 4, 1, row.h - 8, ct.ink);
        }
    }
    let count = qs_count_rect(l);
    label(frame, count.x, count.y + 2, &q.count, ct.dim, 255, ct.face);
    let note = Rect { x: qs_dialog_rect(l).x + 10, y: qs_dialog_rect(l).bottom() - 38, w: qs_dialog_rect(l).w - 20, h: 14 };
    label(frame, note.x, note.y, &q.note, ct.dim, 255, ct.face);
    for (i, text) in [(0, "Select"), (1, "Cancel")] {
        let b = qs_button_rect(l, i);
        let live = i == 0;
        fill(frame, b, if live { ct.raised } else { ct.face });
        bevel(frame, b, ct);
        label(frame, b.x + PAD + 8, b.y + 5, text, if live { ct.ink } else { ct.dim }, 255, if live { ct.raised } else { ct.face });
    }
}

/// The Find and replace dialog, drawn over everything below it.
pub fn draw_find_dialog(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(f) = &c.find else { return };
    dialog_frame(frame, find_dialog_rect(l), "Find and replace", ct);
    let values: [&str; 9] = [&f.what, &f.with, &f.case, &f.whole, &f.wild, &f.kinds[0], &f.kinds[1], &f.kinds[2], &f.scope];
    for (i, name) in FIND_ROWS.iter().enumerate() {
        let row = find_row_rect(l, i);
        // the first two rows are text fields; the rest are check boxes and the scope read-out
        let field = i < 2;
        let live = i >= 2;
        dialog_row(frame, row, name, values.get(i).copied().unwrap_or(""), live, field, ct);
        if field && f.field == Some(i) {
            let x = dlg_value_x(row) + text_width(values.get(i).copied().unwrap_or("")) + 1;
            frame.fill_rect(x, row.y + 4, 1, row.h - 8, ct.ink);
        }
    }
    let box_rect = find_results_rect(l);
    fill(frame, box_rect, 0x00FFFFFF);
    border(frame, box_rect, ct.shadow);
    let rows = find_result_rows(l);
    for i in 0..rows {
        let Some(line) = f.results.get(f.scroll + i) else { break };
        let r = find_result_row_rect(l, i);
        if i % 2 == 1 {
            fill(frame, r, ct.raised);
        }
        label(frame, r.x + 3, r.y, line, ct.ink, 255, if i % 2 == 1 { ct.raised } else { 0x00FFFFFF });
    }
    let count = Rect { x: find_dialog_rect(l).x + 10, y: find_dialog_rect(l).bottom() - 48, w: 240, h: 14 };
    label(frame, count.x, count.y, &f.count, ct.dim, 255, ct.face);
    let note = Rect { x: count.x + 250.min(find_dialog_rect(l).w / 2), y: count.y, w: 200, h: 14 };
    label(frame, note.x, note.y, &f.note, ct.dim, 255, ct.face);
    for (i, text) in [(0, "Select found"), (1, "Replace all"), (2, "Close")] {
        let b = find_button_rect(l, i);
        let live = i != 2;
        fill(frame, b, if live { ct.raised } else { ct.face });
        bevel(frame, b, ct);
        label(frame, b.x + PAD, b.y + 4, text, if live { ct.ink } else { ct.dim }, 255, if live { ct.raised } else { ct.face });
    }
}

/// The Plot dialog, drawn over the welcome panel and the drawing.
pub fn draw_plot_dialog(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let Some(d) = &c.plot else { return };
    let r = plot_dialog_rect(l);
    fill(frame, r, ct.face);
    border(frame, r, ct.shadow);
    let head = Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: 22 };
    fill(frame, head, ct.selected);
    label(frame, head.x + PAD, head.y + 5, "Plot to PDF", ct.selected_ink, 255, ct.selected);
    // the rows are fields: the value is what clicking changes
    // the value column is as wide as the longest row name: "Orientation" is wider than the 60 px the first four rows
    // needed, and a label that runs into its own field is unreadable
    let label_w = ["Ink", "Pen", "Area", "Paper", "Orientation", "Scale"].iter().map(|n| text_width(n)).max().unwrap_or(60).max(60);
    for i in 0..6 {
        let row = plot_row_rect(l, i);
        let (name, value) = match i {
            0 => ("Ink", d.ink.clone()),
            1 => ("Pen", format!("{} mm", d.pen)),
            2 => ("Area", d.areas.get(d.area).cloned().unwrap_or_default()),
            3 => ("Paper", d.papers.get(d.paper).cloned().unwrap_or_default()),
            4 => ("Orientation", if d.portrait { "Portrait".to_string() } else { "Landscape".to_string() }),
            _ => ("Scale", d.scales.get(d.scale).cloned().unwrap_or_default()),
        };
        label(frame, row.x, row.y + 4, name, ct.dim, 255, ct.face);
        let field = Rect { x: row.x + label_w + 12, y: row.y, w: row.w - label_w - 12, h: row.h };
        fill(frame, field, ct.field);
        border(frame, field, ct.shadow);
        label(frame, field.x + PAD, field.y + 4, &value, ct.ink, 255, ct.field);
    }
    // the preview: the page as paper, and the lines the plot would draw on it
    let pv = plot_preview_rect(l);
    // the paper's own shape: a landscape A4 and a portrait A3 must not look like the same page
    let (pw, ph) = d
        .preview
        .as_ref()
        .map_or((d.papers.get(d.paper).map_or(1.414, |_| 1.414), 1.0), |p| if p.w > 0.0 && p.h > 0.0 { (p.w, p.h) } else { (1.414, 1.0) });
    let (box_w, box_h) = {
        let inner = (pv.w as f64, pv.h as f64);
        let sc = (inner.0 / pw).min(inner.1 / ph);
        ((pw * sc) as i64, (ph * sc) as i64)
    };
    let pv = Rect { x: pv.x + (pv.w - box_w) / 2, y: pv.y + (pv.h - box_h) / 2, w: box_w.max(8), h: box_h.max(8) };
    fill(frame, pv, 0x00FF_FFFF);
    border(frame, pv, ct.shadow);
    if let Some(p) = &d.preview {
        if p.w > 0.0 && p.h > 0.0 {
            // millimetres -> the box, y up, with a margin so nothing sits on the paper's edge
            let (mw, mh) = (p.w + 20.0, p.h + 20.0);
            let sc = (pv.w as f64 / mw).min(pv.h as f64 / mh);
            let (ox, oy) = (pv.x as f64 + (pv.w as f64 - p.w * sc) / 2.0, pv.y as f64 + (pv.h as f64 - p.h * sc) / 2.0);
            let to_px = |x: f64, y: f64| (ox + x * sc, oy + (p.h - y) * sc);
            for s in &p.segs {
                let (x0, y0) = to_px(s[0], s[1]);
                let (x1, y1) = to_px(s[2], s[3]);
                frame.line(x0, y0, x1, y1, ct.ink);
            }
        }
        if !p.scale.is_empty() {
            label(frame, pv.x, pv.bottom() + 3, &p.scale, ct.dim, 255, ct.face);
        }
    }
    if !d.note.is_empty() {
        label(frame, r.x + 12, pv.bottom() + 16, &d.note, ct.dim, 255, ct.face);
    }
    for i in 0..2 {
        let b = plot_button_rect(l, i);
        fill(frame, b, ct.raised);
        bevel(frame, b, ct);
        label(frame, b.x + PAD, b.y + 5, if i == 0 { "Plot" } else { "Cancel" }, ct.ink, 255, ct.raised);
    }
}

/// The welcome panel, drawn *after* the drawing: it is modal over the canvas, so the plan must not paint over it
/// (the first frame had the plan showing through it, which is what a modal drawn in the band pass looks like).
pub fn draw_welcome(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let face = ct.face;
    let ink = ct.ink;
    if let Some(w) = &c.welcome {
        let r = welcome_rect(l);
        fill(frame, r, face);
        border(frame, r, ct.shadow);
        let head = Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: 22 };
        fill(frame, head, ct.selected);
        label(frame, head.x + PAD, head.y + 5, &w.title, ct.selected_ink, 255, ct.selected);
        let mut y = head.bottom() + 6;
        for line in &w.lines {
            // wrap to the panel: the fixed-width face is wider than the mockup's, so an unwrapped line runs off the edge
            for piece in wrap(line, r.w - 20) {
                if y > r.bottom() - 44 {
                    break;
                }
                label(frame, r.x + 10, y, &piece, ink, 255, face);
                y += 12;
            }
        }
        for i in 0..w.buttons.len() {
            if let Some(b) = welcome_button(l, c, i) {
                fill(frame, b, ct.raised);
                bevel(frame, b, ct);
                label(frame, b.x + PAD, b.y + 6, &w.buttons[i], ink, 255, ct.raised);
            }
        }
    }
}

/// The rectangles the bands put their items in. `hit` uses these and so do the tests, so a click and an assertion
/// cannot disagree about where the twelfth toggle is.
pub fn tool_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    if i >= c.tools.len() {
        return None;
    }
    let per_row = per_row_for_width(l.tools.w);
    let (col, row) = (i % per_row, i / per_row);
    let row_h = crate::icons::TOOLBAR_BUTTON + 2 * TOOL_PAD;
    let r = Rect {
        x: l.tools.x + PAD + i64::try_from(col).unwrap_or(0) * (crate::icons::TOOLBAR_BUTTON + TOOL_GAP),
        y: l.tools.y + TOOL_PAD + i64::try_from(row).unwrap_or(0) * row_h,
        w: crate::icons::TOOLBAR_BUTTON,
        h: crate::icons::TOOLBAR_BUTTON,
    };
    if r.right() >= l.tools.right() - PAD || r.bottom() > l.tools.bottom() {
        return None;
    }
    Some(r)
}

/// The gap between two toolbar buttons, in SerenityOS's own toolbar strip.
pub const TOOL_GAP: i64 = 2;

/// The padding above a toolbar button inside its band.
pub const TOOL_PAD: i64 = 2;

/// The dock header's height: the ribbon's band when there is one (the mockup), else a fixed row. The classic
/// workspace has no ribbon band (height 0), and the dock tabs must not collapse with it.
pub const DOCK_HEAD_H: i64 = 30;
/// A dock action button's height (the ribbon header's old `tools.h - 6`).
pub const DOCK_BUTTON_H: i64 = 22;

pub fn dock_head_h(l: &Layout) -> i64 {
    if l.ribbon.h > 0 { l.ribbon.h } else { DOCK_HEAD_H }
}

/// Which tool button a point is on, if any: what the status row names while the pointer is there.
pub fn tool_at(l: &Layout, c: &Chrome, x: f64, y: f64) -> Option<usize> {
    (0..c.tools.len()).find(|i| tool_rect(l, c, *i).is_some_and(|r| r.contains(x, y)))
}

/// The rectangle of menu bar title `i`.
/// The gap after a menu title: SerenityOS's menu bar is as tight as its font allows, so a narrow window gets the
/// smaller padding - at 640 px the ten titles only fit with it.
pub fn menu_pad(l: &Layout) -> i64 {
    if l.menu.w < 900 { PAD } else { PAD * 2 }
}

/// One menu title's width, padding included.
pub fn menu_title_w(l: &Layout, title: &str) -> i64 {
    text_width_at(title, MENU_TEXT) + menu_pad(l)
}

/// Where the last menu title ends: the title on the right must not be drawn over it.
pub fn menu_titles_end(l: &Layout, c: &Chrome) -> i64 {
    l.menu.x + PAD + c.menus.iter().map(|m| menu_title_w(l, &m.title)).sum::<i64>()
}

/// Whether the window has room for the title on the right of the menu bar: it is the first thing dropped when the
/// titles need the space (a 640 px window has no room for both, and "CadCraft - 2D drafting" is worth less than HELP).
pub fn title_shown(l: &Layout, c: &Chrome) -> bool {
    !c.title.is_empty() && menu_titles_end(l, c) + 8 + text_width_at(&c.title, MENU_TEXT) + PAD <= l.menu.right()
}

pub fn menu_title_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let mut x = l.menu.x + PAD;
    for (k, m) in c.menus.iter().enumerate() {
        let w = menu_title_w(l, &m.title);
        if k == i {
            return Some(Rect { x, y: l.menu.y, w, h: l.menu.h });
        }
        x += w;
    }
    None
}

/// The drop-down of menu `i`, if it is open: under the title, as wide as its longest row.
pub fn menu_dropdown_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let m = c.menus.get(i)?;
    let title = menu_title_rect(l, c, i)?;
    let widest = m
        .items
        .iter()
        .map(|it| text_width(&it.label) + text_width(&it.shortcut) + PAD * 6)
        .max()
        .unwrap_or(80)
        .max(text_width(&m.title) + PAD * 4);
    // keep it on screen
    let x = title.x.min(l.menu.right() - widest - 2);
    Some(Rect { x, y: l.menu.bottom(), w: widest, h: m.items.len() as i64 * MENU_ROW_H + PAD })
}

/// The row height of a drop-down item, and its rectangle inside the drop-down.
pub const MENU_ROW_H: i64 = 18;

pub fn menu_item_rect(l: &Layout, c: &Chrome, i: usize, item: usize) -> Option<Rect> {
    let r = menu_dropdown_rect(l, c, i)?;
    if item >= c.menus.get(i)?.items.len() {
        return None;
    }
    Some(Rect { x: r.x + 1, y: r.y + 2 + item as i64 * MENU_ROW_H, w: r.w - 2, h: MENU_ROW_H })
}

/// The row `i` of the properties table: where a click on its value goes.
pub fn property_row_rect(l: &Layout, c: &Chrome, i: usize) -> Rect {
    // the table starts under the "Properties" header (PAD + 2, then 14 for the header); rows are 16 px high, or 28
    // when the value sits on its own line (a text's contents)
    let table_y = l.right.y + PAD + 2 + 14;
    let mut y = table_y + 3;
    for (j, row) in c.properties.iter().enumerate() {
        let h = if row.wide { 28 } else { 16 };
        if j == i {
            let full = Rect { x: l.right.x + PAD, y, w: l.right.w - PAD * 2, h };
            // the whole row is the value's field (the label is a read-out), which is what a click needs
            return Rect { x: full.x + 4, y, w: full.w - 8, h };
        }
        y += h;
    }
    Rect { x: l.right.x + PAD, y, w: l.right.w - PAD * 2, h: 16 }
}

/// Where the layer list is, and the rectangle of row `i` in it.
pub fn layer_list_rect(l: &Layout) -> Rect {
    let new_layer = Rect { x: l.left.x + PAD * 2, y: l.left.y + dock_head_h(l) + PAD, w: l.left.w - PAD * 4, h: DOCK_BUTTON_H };
    Rect {
        x: l.left.x + PAD * 2,
        y: new_layer.bottom() + PAD,
        w: l.left.w - PAD * 4,
        h: (l.left.bottom() - 46).max(0) - (new_layer.bottom() + PAD),
    }
}

/// How wide one flag cell of a dock row is: the four of them sit at the row's right edge, left to right as plot,
/// lock, freeze, on (`SER125`).
pub const DOCK_CELL_W: i64 = 9;

/// The four cells a dock row has.
pub const DOCK_CELLS: usize = 4;

/// Cell `cell` of dock row `i`.
pub fn dock_cell_rect(l: &Layout, i: usize, cell: usize) -> Option<Rect> {
    if cell >= DOCK_CELLS {
        return None;
    }
    let r = layer_row_rect(l, i)?;
    let x = r.right() - 3 - (DOCK_CELLS - cell) as i64 * DOCK_CELL_W;
    Some(Rect { x, y: r.y + 2, w: DOCK_CELL_W, h: r.h - 3 })
}

pub fn layer_row_rect(l: &Layout, i: usize) -> Option<Rect> {
    let list = layer_list_rect(l);
    let y = list.y + 1 + i as i64 * layer_row_h();
    (list.h > layer_row_h() && y + layer_row_h() <= list.bottom()).then_some(Rect { x: list.x + 1, y, w: list.w - 2, h: layer_row_h() - 1 })
}

/// The left dock's tab `i`: a tab is as wide as its own label (an equal split clipped "Sheet set" at 200 px wide).
pub fn dock_tab_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let mut x = l.left.x + PAD;
    for (n, tab) in c.dock_tabs.iter().enumerate() {
        let w = text_width(tab) + PAD * 4;
        if n == i {
            return Some(Rect { x, y: l.left.y + PAD, w, h: dock_head_h(l) - PAD });
        }
        x += w;
    }
    None
}

/// One of the left dock's action buttons: under the tabs, above the list. Button `i` of [`Chrome::dock_buttons`]; what
/// each one does is the open tab's business.
pub fn dock_button_rect_at(l: &Layout, c: &Chrome, i: usize) -> Rect {
    let total = (l.left.w - PAD * 4).max(1);
    let n = c.dock_buttons.len().max(1) as i64;
    let gap = PAD;
    let w = ((total - gap * (n - 1)) / n).max(1);
    Rect { x: l.left.x + PAD * 2 + i as i64 * (w + gap), y: l.left.y + dock_head_h(l) + PAD, w, h: DOCK_BUTTON_H }
}

/// The first of them: the tab's own action ("New layer", "Edit block", "New sheet").
pub fn dock_button_rect(l: &Layout) -> Rect {
    // the old single-button width, which the tests and the screenshots were measured against
    Rect { x: l.left.x + PAD * 2, y: l.left.y + dock_head_h(l) + PAD, w: l.left.w - PAD * 4, h: DOCK_BUTTON_H }
}

pub fn plot_rect(l: &Layout) -> Rect {
    Rect { x: l.right.x + PAD, y: l.right.bottom() - 44, w: l.right.w - PAD * 2, h: 28 }
}

pub fn sheet_tab_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let mut x = sheet_tabs_x(l, c);
    for (k, tab) in c.sheet_tabs.iter().enumerate() {
        let w = text_width(tab) + PAD * 4;
        if k == i {
            return Some(Rect { x, y: l.tabs.y + 1, w, h: l.tabs.h - 2 });
        }
        x += w;
    }
    if i == c.sheet_tabs.len() {
        // the "+" after the last tab
        return Some(Rect { x, y: l.tabs.y + 1, w: text_width("+") + PAD * 2, h: l.tabs.h - 2 });
    }
    None
}

/// The status row's toggles are a tick cell and a label, the same language the layer rows use: a filled cell when the
/// switch is on, a hollow one when it is off, and the label always at the same x so flipping a switch does not move the
/// row (SER144 - the full-width white well made the row look overlaid, and the text sat outside its own box).
pub const TOGGLE_CELL: i64 = 7;

/// The gap between a toggle's cell and its label.
pub const TOGGLE_GAP: i64 = 5;

/// Control `i`'s label start: the cell plus the gap.
fn toggle_label_x(x: i64) -> i64 {
    x + TOGGLE_CELL + TOGGLE_GAP
}

/// A control's height in the status row: the whole row, so a click anywhere on the label works.
fn toggle_h(l: &Layout) -> i64 {
    l.status.h - 4
}

pub fn toggle_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let mut x = l.status.x + PAD * 2 + text_width(&c.coordinates) + PAD * 3;
    for (k, (name, _)) in c.toggles.iter().enumerate() {
        let w = TOGGLE_CELL + TOGGLE_GAP + text_width(name);
        if k == i {
            return Some(Rect { x, y: l.status.y + 2, w, h: toggle_h(l) });
        }
        x += w + PAD * 2;
    }
    None
}

/// The tick cell of control `i`: a 7x7 box, filled when the switch is on.
pub fn toggle_cell_rect(l: &Layout, c: &Chrome, i: usize) -> Option<Rect> {
    let r = toggle_rect(l, c, i)?;
    Some(Rect { x: r.x, y: r.y + 4, w: TOGGLE_CELL, h: TOGGLE_CELL })
}

/// The object-snap control's rectangle in the status row: after the toggles.
pub fn osnap_rect(l: &Layout, c: &Chrome) -> Option<Rect> {
    let mut x = l.status.x + PAD * 2 + text_width(&c.coordinates) + PAD * 3;
    for (name, _) in &c.toggles {
        x += TOGGLE_CELL + TOGGLE_GAP + text_width(name) + PAD * 3;
    }
    let label = format!("OSNAP {}", c.osnap.as_deref()?);
    Some(Rect { x, y: l.status.y + 2, w: TOGGLE_CELL + TOGGLE_GAP + text_width(&label), h: toggle_h(l) })
}

/// The action a click at `(x, y)` means, if any. The geometry here mirrors `draw`'s arithmetic exactly - the two are
/// kept in one file so a mismatch is a one-line diff, not a hunt.
pub fn hit(l: &Layout, c: &Chrome, x: f64, y: f64) -> Option<Action> {
    // a question about losing work is the topmost thing there is
    if c.ask.is_some() && ask_dialog_rect(l).contains(x, y) {
        for i in 0..c.ask.as_ref().map_or(0, |a| a.buttons.len()) {
            if ask_button_rect(l, c, i).is_some_and(|b| b.contains(x, y)) {
                return Some(Action::AskButton(i));
            }
        }
        return Some(Action::Ask);
    }
    // the two object-finding dialogs are the topmost things when they are up: they are what the person asked for
    if c.qs.is_some() && qs_dialog_rect(l).contains(x, y) {
        for i in 0..QS_ROWS.len() {
            if qs_row_rect(l, i).contains(x, y) {
                return Some(Action::QsRow(i));
            }
        }
        for i in 0..2 {
            if qs_button_rect(l, i).contains(x, y) {
                return Some(Action::QsButton(i));
            }
        }
        return Some(Action::QsDialog);
    }
    if c.find.is_some() && find_dialog_rect(l).contains(x, y) {
        for i in 0..FIND_ROWS.len() {
            if find_row_rect(l, i).contains(x, y) {
                return Some(Action::FindRow(i));
            }
        }
        if find_results_rect(l).contains(x, y) {
            return Some(Action::FindResults);
        }
        for i in 0..3 {
            if find_button_rect(l, i).contains(x, y) {
                return Some(Action::FindButton(i));
            }
        }
        return Some(Action::FindDialog);
    }
    // the suggestion list is a popup over the drawing: a click on it completes the line, and a click on a row that
    // is not a control never reaches the canvas
    if let Some(r) = palette_rect(l, c)
        && r.contains(x, y)
    {
        for i in 0..palette_rows(c) {
            if palette_row_rect(l, c, i).is_some_and(|row| row.contains(x, y)) {
                return Some(Action::PaletteRow(i));
            }
        }
        return Some(Action::Palette);
    }
    // the Settings dialog is the topmost thing when it is up
    if c.settings.is_some() && settings_dialog_rect(l, c).contains(x, y) {
        if settings_close_rect(l, c).contains(x, y) {
            return Some(Action::SettingsClose);
        }
        for i in 0..c.settings.as_ref().map_or(0, |s| s.rows.len()) {
            if settings_row_rect(l, c, i).contains(x, y) {
                return Some(Action::SettingsRow(i));
            }
        }
        return Some(Action::SettingsRow(usize::MAX));
    }
    // the Help panel is modal too, and the topmost of the three
    if c.help.is_some() && help_panel_rect(l).contains(x, y) {
        if help_close_rect(l).contains(x, y) {
            return Some(Action::HelpClose);
        }
        if help_scroll_rect(l, true).contains(x, y) {
            return Some(Action::HelpScroll(-1));
        }
        if help_scroll_rect(l, false).contains(x, y) {
            return Some(Action::HelpScroll(1));
        }
        return Some(Action::HelpPanel);
    }
    // the Plot dialog is modal over everything below it
    if c.plot.is_some() && plot_dialog_rect(l).contains(x, y) {
        for i in 0..6 {
            if plot_row_rect(l, i).contains(x, y) {
                return Some(Action::PlotRow(i));
            }
            if plot_button_rect(l, i).contains(x, y) {
                return Some(Action::PlotButton(i));
            }
        }
        return Some(Action::PlotDialog);
    }
    // the welcome panel is modal over the canvas: a click on it is never a drawing click
    if c.welcome.is_some() && welcome_rect(l).contains(x, y) {
        for i in 0..c.welcome.as_ref().map_or(0, |w| w.buttons.len()) {
            if welcome_button(l, c, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::WelcomeButton(i));
            }
        }
        return Some(Action::Welcome);
    }
    // the open dialog owns its rectangle: a click on a row opens that drawing, and clicking it never reaches the canvas
    // an open drop-down owns its rectangle, wherever it lies
    if let Some(open) = c.menu_open
        && let Some(menu) = c.menus.get(open)
        && let Some(r) = menu_dropdown_rect(l, c, open)
        && r.contains(x, y)
    {
        for i in 0..menu.items.len() {
            if menu_item_rect(l, c, open, i).is_some_and(|row| row.contains(x, y)) {
                return Some(Action::MenuItem(open, i));
            }
        }
        // the padding around the rows: the click belongs to the menu, not to the drawing
        return Some(Action::MenuTitle(open));
    }
    // menu titles, left to right
    if l.menu.contains(x, y) {
        for i in 0..c.menus.len() {
            if menu_title_rect(l, c, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::MenuTitle(i));
            }
        }
        return None;
    }
    // the tabs band: the document tabs come first, then the sheets of the open one
    if l.tabs.contains(x, y) {
        for i in 0..c.docs.len() {
            if let Some(close) = doc_close_rect(l, c, i)
                && close.contains(x, y)
            {
                return Some(Action::DocClose(i));
            }
            if doc_tab_rect(l, c, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::DocTab(i));
            }
        }
    }
    // ribbon tabs
    if l.ribbon.contains(x, y) {
        let mut x0 = l.ribbon.x + PAD;
        for (i, tab) in c.ribbon_tabs.iter().enumerate() {
            let w = text_width(tab) + PAD * 4;
            if x >= x0 as f64 && x < (x0 + w) as f64 {
                return Some(Action::RibbonTab(i));
            }
            x0 += w;
        }
        return None;
    }
    // tool strip
    if l.tools.contains(x, y) {
        for i in 0..c.tools.len() {
            if tool_rect(l, c, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::Tool(i));
            }
        }
        return None;
    }
    // left dock: tabs, New layer, then the layer rows
    if l.left.contains(x, y) {
        if y < (l.left.y + PAD + dock_head_h(l) - PAD) as f64 {
            for i in 0..c.dock_tabs.len() {
                if dock_tab_rect(l, c, i).is_some_and(|r| r.contains(x, y)) {
                    return Some(Action::DockTab(i));
                }
            }
        }
        if let Some(i) = (0..c.dock_buttons.len()).find(|i| dock_button_rect_at(l, c, *i).contains(x, y)) {
            return Some(Action::DockButton(i));
        }
        for i in 0..c.layers.len() {
            // a click on one of the four cells is that flag, on the rest of the row it is the row's own action
            for cell in 0..DOCK_CELLS {
                if dock_cell_rect(l, i, cell).is_some_and(|r| r.contains(x, y)) {
                    return Some(Action::DockCell(i, cell));
                }
            }
            if layer_row_rect(l, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::Layer(i));
            }
        }
        return None;
    }
    // right dock: an editable property's value, then the plot button
    if l.right.contains(x, y) {
        for i in 0..c.properties.len() {
            if c.properties[i].key.is_some() && property_row_rect(l, c, i).contains(x, y) {
                return Some(Action::Property(i));
            }
        }
        return plot_rect(l).contains(x, y).then_some(Action::Plot);
    }
    // sheet tabs
    if l.tabs.contains(x, y) {
        for i in 0..=c.sheet_tabs.len() {
            if sheet_tab_rect(l, c, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::SheetTab(i));
            }
        }
        return None;
    }
    // status toggles
    if l.status.contains(x, y) {
        for i in 0..c.toggles.len() {
            if toggle_rect(l, c, i).is_some_and(|r| r.contains(x, y)) {
                return Some(Action::Toggle(i));
            }
        }
        if osnap_rect(l, c).is_some_and(|r| r.contains(x, y)) {
            return Some(Action::Osnap);
        }
        return None;
    }
    None
}

/// Greedy word wrap for the dock's hint, in characters (the face is fixed width).
pub fn wrap(text: &str, width_px: i64) -> Vec<String> {
    // measured, not counted: the face is proportional, so a line's width is the sum of its glyph advances
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && text_width(&candidate) > width_px {
            out.push(core::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// The left dock: its three tabs, the action button for the open tab, the rows, and the hint under them. Extracted so a
/// collapsed dock can be skipped whole (`SER134`).
fn draw_left_dock(frame: &mut Frame<'_>, l: &Layout, c: &Chrome, ct: &ChromeTheme) {
    let (face, ink) = (ct.face, ct.ink);
    let mut tab_x = l.left.x + PAD;
    for (i, tab) in c.dock_tabs.iter().enumerate() {
        // a tab is as wide as its own label: an equal split clipped "Sheet set" to "Sheet s" at 200 px
        let tabs_w = text_width(tab) + PAD * 4;
        let r = Rect { x: tab_x, y: l.left.y + PAD, w: tabs_w, h: dock_head_h(l) - PAD };
        tab_x += tabs_w;
        let bg = if i == c.dock_open { ct.raised } else { face };
        fill(frame, r, bg);
        bevel(frame, r, ct);
        label(frame, r.x + PAD, r.y + 5, tab, if i == c.dock_open { ink } else { ct.dim }, 255, bg);
    }
    let new_layer = dock_button_rect_at(l, c, 0);
    for (i, text) in c.dock_buttons.iter().enumerate() {
        let r = dock_button_rect_at(l, c, i);
        fill(frame, r, ct.raised);
        bevel(frame, r, ct);
        // centred: three buttons share the dock's width, so a left-aligned label would sit against the rule
        let tw = text_width(text);
        label(frame, r.x + ((r.w - tw) / 2).max(PAD), r.y + 5, text, ink, 255, ct.raised);
    }

    // the layer list: a sunken white field with 22 px rows
    let list = Rect {
        x: l.left.x + PAD * 2,
        y: new_layer.bottom() + PAD,
        w: l.left.w - PAD * 4,
        // the hint takes the last three lines under the list, as the mockup has it
        h: (l.left.bottom() - 46).max(0) - (new_layer.bottom() + PAD),
    };
    if list.h > layer_row_h() {
        fill(frame, list, ct.field);
        border(frame, list, ct.shadow);
        let mut y = list.y + 1;
        for (i, row) in c.layers.iter().enumerate() {
            let r = Rect { x: list.x + 1, y, w: list.w - 2, h: layer_row_h() - 1 };
            if r.bottom() > list.bottom() {
                break;
            }
            let (bg, fg) = if row.current { (ct.selected, ct.selected_ink) } else { (ct.field, ink) };
            if row.current {
                fill(frame, r, bg);
            }
            let _ = i;
            // the current-layer dot, the colour swatch, then the name (x offsets measured from the mockup)
            let dot = if row.current { fg } else { ct.shadow };
            frame.fill_rect(r.x + 4, r.y + 5, 9, 9, dot);
            if !row.current {
                frame.fill_rect(r.x + 5, r.y + 6, 7, 7, ct.field);
            }
            frame.fill_rect(r.x + 18, r.y + 4, 12, 10, row.rgb & 0x00FF_FFFF);
            border(frame, Rect { x: r.x + 18, y: r.y + 4, w: 12, h: 10 }, ct.shadow);
            let alpha = if row.off { 110 } else { 255 };
            label(frame, r.x + 36, r.y + 5, &row.name, fg, alpha, bg);
            // the four flag cells - plot, lock, freeze, on - filled when the flag is on and hollow when it is not.
            // They are a layer's business: a block or sheet row has none.
            if c.dock_open == 0 {
                for (cell, on) in [row.plot, row.locked, row.frozen, row.on].iter().enumerate() {
                    let Some(cr) = dock_cell_rect(l, i, cell) else { break };
                    let box_r = Rect { x: cr.x + 1, y: cr.y + 2, w: 7, h: 7 };
                    if *on {
                        fill(frame, box_r, fg);
                    } else {
                        border(frame, box_r, if row.current { ct.selected_ink } else { ct.shadow });
                    }
                }
            }
            y += layer_row_h();
        }
    }
    if !c.hint.is_empty() {
        let hint_y = (list.bottom() + PAD + 2).min(l.left.bottom() - 38);
        for (i, text) in wrap(&c.hint, l.left.w - PAD * 4).iter().take(3).enumerate() {
            label(frame, l.left.x + PAD * 2, hint_y + i as i64 * 12, text, ct.dim, 255, face);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S8b: the classic workspace has no ribbon band, and its tools band is as many rows as the buttons need; the
    /// ribbon keeps its one tabbed strip.
    #[test]
    fn the_classic_workspace_has_no_ribbon_band_and_wraps_its_tool_rows() {
        let m = Metrics::default();
        let ribbon = layout_for(1024, 768, m, Presentation::Ribbon, 1);
        let classic = layout_for(1024, 768, m, Presentation::Classic, 3);
        assert!(ribbon.ribbon.h > 0);
        assert_eq!(classic.ribbon.h, 0, "the classic workspace has no ribbon band");
        assert_eq!(classic.tools.h, m.tools_h * 3);
        assert_eq!(classic.tools.y, classic.menu.bottom(), "the rows start where the ribbon was");
        assert!(classic.canvas.y > ribbon.canvas.y, "the rows take the drawing's space");
        // how many 24 px buttons fit across, and how many rows a count needs
        assert_eq!(per_row_for_width(1024), 39);
        assert_eq!(per_row_for_width(900), 34);
        assert_eq!(rows_for_tools(1, 1024), 1);
        assert_eq!(rows_for_tools(39, 1024), 1);
        assert_eq!(rows_for_tools(40, 1024), 2);
        assert_eq!(rows_for_tools(0, 1024), 1, "an empty strip is still one row tall");
        assert_eq!(per_row_for_width(10), 1, "a tiny window still gets one reachable button");
    }

    /// Every button of the classic rows is where the painter drew it, on every row, and `hit` finds it (so a click
    /// cannot land on the wrong tool when the rows wrap).
    #[test]
    fn every_classic_tool_button_is_reachable_across_rows() {
        let m = Metrics::default();
        let mut c = chrome();
        c.presentation = Presentation::Classic;
        c.tools = (0..60).map(|_| ToolButton::new("Tool", "T", "LINE", "line")).collect();
        let rows = rows_for_tools(c.tools.len(), 1024);
        let l = layout_for(1024, 768, m, Presentation::Classic, rows);
        let mut last_y = None;
        for i in 0..c.tools.len() {
            let r = tool_rect(&l, &c, i).unwrap_or_else(|| panic!("button {i} has no rectangle"));
            assert_eq!(hit(&l, &c, (r.x + 3) as f64, (r.y + 3) as f64), Some(Action::Tool(i)), "button {i}");
            assert!((r.x + r.w) <= l.tools.right() - PAD, "button {i} runs off the band: {r:?}");
            if let Some(y) = last_y {
                assert!(r.y >= y, "button {i} goes back up a row");
            }
            last_y = Some(r.y);
        }
        // the first button of the second row is below the first row's top
        let first = tool_rect(&l, &c, 0).expect("first");
        let second_row = tool_rect(&l, &c, per_row_for_width(1024)).expect("second row");
        assert!(second_row.y > first.y, "the second row did not wrap");
    }

    /// The Help panel is modal over the drawing, and its own three controls are the only things a click can reach.
    #[test]
    fn the_help_panel_is_modal_and_its_buttons_are_reachable() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        c.help = Some(HelpPanel {
            title: "Help — commands".into(),
            lines: (0..60).map(|i| format!("NAME{i:<10} ALIAS")).collect(),
            scroll: 0,
            note: "Esc or Close".into(),
        });
        let r = help_panel_rect(&l);
        assert!(r.w <= l.canvas.w && r.h <= l.canvas.h, "the panel must fit its canvas");
        assert!(help_rows(&l) >= 10, "a 380 px panel with 14 px lines shows a useful number of them: {}", help_rows(&l));
        // the three controls
        let close = help_close_rect(&l);
        assert_eq!(hit(&l, &c, (close.x + 2) as f64, (close.y + 2) as f64), Some(Action::HelpClose));
        let up = help_scroll_rect(&l, true);
        assert_eq!(hit(&l, &c, (up.x + 2) as f64, (up.y + 2) as f64), Some(Action::HelpScroll(-1)));
        let down = help_scroll_rect(&l, false);
        assert_eq!(hit(&l, &c, (down.x + 2) as f64, (down.y + 2) as f64), Some(Action::HelpScroll(1)));
        // a click on the list is not a row and not a drawing click
        let row = help_row_rect(&l, 0);
        assert_eq!(hit(&l, &c, (row.x + 4) as f64, (row.y + 4) as f64), Some(Action::HelpPanel));
        // and it covers what is under it: a drawing click inside the panel is not a pick
        assert!(r.contains((r.x + r.w / 2) as f64, (r.y + r.h / 2) as f64));
        c.help = None;
        assert_ne!(
            hit(&l, &c, (row.x + 4) as f64, (row.y + 4) as f64),
            Some(Action::HelpPanel),
            "with no panel the same point is the drawing"
        );
    }

    fn chrome() -> Chrome {
        Chrome {
            title: "CadCraft — 2D drafting".to_string(),
            presentation: Presentation::Classic,
            menus: vec![
                Menu { title: "File".into(), items: vec![MenuItem::run("New", "", "NEW"), MenuItem::ui("Save", "Ctrl+S", "save")] },
                Menu { title: "View".into(), items: vec![MenuItem::ui("Fit", "F", "fit")] },
            ],
            menu_open: None,
            ribbon_tabs: vec!["Draw".into(), "Modify".into()],
            ribbon_open: 0,
            tools: vec![ToolButton::new("Line", "L", "LINE", "line"), ToolButton::new("Circle", "C", "CIRCLE", "circle")],
            dock_tabs: vec!["Layers".into(), "Blocks".into()],
            dock_open: 0,
            layers: vec![PanelRow {
                name: "0".into(),
                rgb: 0xFFFFFF,
                off: false,
                current: true,
                plot: true,
                locked: false,
                frozen: false,
                on: true,
            }],
            sheet_tabs: vec!["Model".into(), "Sheet 1".into()],
            sheet_open: 0,
            docs: Vec::new(),
            doc_open: 0,
            properties: vec![PropertyRow::read("Object", "Line"), PropertyRow::edit("Layer", "0", "layer")],
            hint: "The filled dot is the current layer".into(),
            command: String::new(),
            prompt: String::new(),
            toggles: vec![("Grid".into(), true), ("Ortho".into(), false)],
            osnap: Some("all".into()),
            coordinates: "0, 0".into(),
            hover: None,
            version: format!("CadCraft {}", env!("CARGO_PKG_VERSION")),
            welcome: None,
            plot: None,
            settings: None,
            help: None,
            qs: None,
            find: None,
            palette: None,
            ask: None,
            dock_buttons: vec!["New layer".into(), "Rename".into(), "Delete".into()],
            tools_active: None,
            edit: None,
        }
    }

    #[test]
    fn the_canvas_is_what_the_bands_leave() {
        let l = layout(1024, 768, Metrics::default());
        assert_eq!(l.menu.y, 0);
        assert_eq!(l.ribbon.y, l.menu.bottom());
        assert_eq!(l.tools.y, l.ribbon.bottom());
        assert_eq!(l.canvas.y, l.tools.bottom());
        assert_eq!(l.canvas.bottom(), l.tabs.y);
        assert_eq!(l.left.right(), l.canvas.x);
        assert_eq!(l.canvas.right(), l.right.x);
        assert_eq!(l.status.bottom(), 768);
        assert!(l.canvas.w > 400 && l.canvas.h > 400, "canvas {:?}", l.canvas);
    }

    #[test]
    fn a_window_too_small_for_the_chrome_still_has_a_canvas() {
        let l = layout(200, 120, Metrics::default());
        assert_eq!(l.canvas.w, 200);
        assert_eq!(l.canvas.h, 120);
        assert!(l.menu.empty() && l.left.empty() && l.tabs.empty());
    }

    #[test]
    fn a_narrow_window_shrinks_the_docks_before_the_canvas() {
        let wide = layout(1400, 768, Metrics::default());
        let narrow = layout(700, 768, Metrics::default());
        assert_eq!(wide.left.w, Metrics::default().left_w);
        assert!(narrow.left.w < wide.left.w, "{} vs {}", narrow.left.w, wide.left.w);
        assert!(narrow.canvas.w > 250, "canvas {}", narrow.canvas.w);
    }

    #[test]
    fn every_band_has_an_action_where_it_draws_one() {
        let l = layout(1024, 768, Metrics::default());
        let c = chrome();
        // a point inside the first item of a band: the bands pad their content by PAD
        let center = |r: Rect| (r.x as f64 + PAD as f64 + 2.0, r.y as f64 + 6.0);
        let (mx, my) = center(l.menu);
        assert_eq!(hit(&l, &c, mx, my), Some(Action::MenuTitle(0)));
        let (rx, ry) = center(l.ribbon);
        assert_eq!(hit(&l, &c, rx, ry), Some(Action::RibbonTab(0)));
        let (tx, ty) = center(l.tools);
        assert_eq!(hit(&l, &c, tx, ty), Some(Action::Tool(0)));
        let (dx, dy) = center(l.left);
        assert_eq!(hit(&l, &c, dx, dy), Some(Action::DockTab(0)));
        let (sx, sy) = center(l.tabs);
        assert_eq!(hit(&l, &c, sx, sy), Some(Action::SheetTab(0)));
        // the canvas is not the chrome's
        let (cx, cy) = (l.canvas.x as f64 + 5.0, l.canvas.y as f64 + 5.0);
        assert_eq!(hit(&l, &c, cx, cy), None);
    }

    #[test]
    fn the_layer_rows_hit_the_row_that_was_drawn() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        c.layers = (0..5)
            .map(|i| PanelRow {
                name: format!("L{i}"),
                rgb: 0x808080,
                off: false,
                current: i == 0,
                plot: true,
                locked: false,
                frozen: false,
                on: true,
            })
            .collect();
        let list_top = l.left.y + l.ribbon.h + PAD + (l.tools.h - 4) + PAD;
        for i in 0..5 {
            let y = (list_top + i * layer_row_h() + 2) as f64;
            let x = (l.left.x + 40) as f64;
            assert_eq!(hit(&l, &c, x, y), Some(Action::Layer(i as usize)), "row {i}");
        }
    }

    #[test]
    fn the_new_layer_button_and_the_plot_button_are_reachable() {
        let l = layout(1024, 768, Metrics::default());
        let c = chrome();
        let nl = dock_button_rect(&l);
        assert_eq!(hit(&l, &c, (nl.x + 4) as f64, (nl.y + 4) as f64), Some(Action::DockButton(0)));
        let plot = Rect { x: l.right.x + PAD, y: l.right.bottom() - 46, w: l.right.w - PAD * 2, h: l.tabs.h };
        assert_eq!(hit(&l, &c, (plot.x + 4) as f64, (plot.y + 4) as f64), Some(Action::Plot));
    }

    #[test]
    fn the_plus_tab_after_the_last_sheet_is_reachable() {
        let l = layout(1024, 768, Metrics::default());
        let c = chrome();
        let x: i64 = l.tabs.x + PAD + c.sheet_tabs.iter().map(|t| text_width(t) + PAD * 4).sum::<i64>();
        assert_eq!(hit(&l, &c, (x + 2) as f64, (l.tabs.y + 4) as f64), Some(Action::SheetTab(c.sheet_tabs.len())));
    }

    #[test]
    fn wrapping_a_hint_keeps_every_word() {
        let lines = wrap("The filled dot is the current layer: new objects go on it", 120);
        let joined = lines.join(" ");
        assert_eq!(joined.split_whitespace().count(), 12);
        assert!(lines.len() > 1, "a 120 px column must wrap: {lines:?}");
        for l in &lines {
            assert!(l.chars().count() <= 20, "line too long: {l:?}");
        }
    }

    #[test]
    fn the_quick_select_dialog_s_rows_and_buttons_are_reachable() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        c.qs = Some(QuickSelectDialog::default());
        let r = qs_dialog_rect(&l);
        assert!(r.x >= l.canvas.x && r.right() <= l.canvas.right(), "the dialog leaves the canvas: {r:?}");
        assert!(r.y >= l.canvas.y && r.bottom() <= l.canvas.bottom(), "the dialog leaves the canvas: {r:?}");
        for i in 0..QS_ROWS.len() {
            let row = qs_row_rect(&l, i);
            assert_eq!(hit(&l, &c, (row.x + 4) as f64, (row.y + 4) as f64), Some(Action::QsRow(i)), "row {i}");
        }
        for i in 0..2 {
            let b = qs_button_rect(&l, i);
            assert_eq!(hit(&l, &c, (b.x + 4) as f64, (b.y + 4) as f64), Some(Action::QsButton(i)), "button {i}");
        }
        // Select sits left of Cancel, and the two do not overlap
        let (select, cancel) = (qs_button_rect(&l, 0), qs_button_rect(&l, 1));
        assert!(select.right() < cancel.x, "Select is the left-hand button: {select:?} {cancel:?}");
        // modal: a click inside the dialog but on no control never reaches the drawing
        assert_eq!(hit(&l, &c, (r.x + r.w / 2) as f64, (r.bottom() - 40) as f64), Some(Action::QsDialog));
    }

    #[test]
    fn the_find_dialog_lists_its_hits_and_offers_its_three_buttons() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        c.find = Some(FindDialog { results: (0..40).map(|i| format!("Text  hit {i}")).collect(), ..FindDialog::default() });
        let r = find_dialog_rect(&l);
        assert!(r.x >= l.canvas.x && r.right() <= l.canvas.right(), "the dialog leaves the canvas: {r:?}");
        assert!(r.bottom() <= l.canvas.bottom(), "the dialog leaves the canvas: {r:?}");
        // every row is a control, and the first two are the text fields
        for i in 0..FIND_ROWS.len() {
            let row = find_row_rect(&l, i);
            assert_eq!(hit(&l, &c, (row.x + 4) as f64, (row.y + 4) as f64), Some(Action::FindRow(i)), "row {i}");
        }
        let list = find_results_rect(&l);
        assert!(find_result_rows(&l) > 1, "the hits list fits one line only");
        assert_eq!(hit(&l, &c, (list.x + 4) as f64, (list.y + 2) as f64), Some(Action::FindResults));
        for i in 0..3 {
            let b = find_button_rect(&l, i);
            assert_eq!(hit(&l, &c, (b.x + 4) as f64, (b.y + 4) as f64), Some(Action::FindButton(i)), "button {i}");
        }
    }

    #[test]
    fn a_dialog_never_covers_the_command_row_it_was_asked_from() {
        let l = layout(1024, 768, Metrics::default());
        for r in [qs_dialog_rect(&l), find_dialog_rect(&l)] {
            assert!(r.bottom() <= l.canvas.bottom(), "{r:?} reaches the command row at {:?}", l.cmd);
            assert!(!r.contains(l.cmd.x as f64, l.cmd.y as f64));
        }
    }

    #[test]
    fn the_suggestion_list_sits_above_the_command_row_and_its_rows_are_reachable() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        c.palette =
            Some(Palette { items: (0..20).map(|i| format!("CMD{i:<10} C{i}")).collect(), sel: 3, scroll: 0, note: "Tab completes".into() });
        let r = palette_rect(&l, &c).expect("a list");
        assert!(r.bottom() <= l.tabs.y, "the popup covers the sheet tabs: {r:?} vs {:?}", l.tabs);
        assert_eq!(r.x, command_field_rect(&l).x, "the popup must start on the command field's edge");
        // it sits over the drawing *and* the dock's foot: what it must not do is leave the window or cover the tabs
        assert!(r.x >= 0 && r.right() <= l.cmd.right(), "the popup leaves the window: {r:?}");
        assert_eq!(palette_rows(&c), PALETTE_MAX_ROWS, "the popup must cap its rows");
        for i in 0..palette_rows(&c) {
            let row = palette_row_rect(&l, &c, i).expect("a row");
            assert_eq!(hit(&l, &c, (row.x + 4) as f64, (row.y + 4) as f64), Some(Action::PaletteRow(i)), "row {i}");
        }
        // the popup swallows the clicks that land on it but not on a row (the note line)
        assert_eq!(hit(&l, &c, (r.x + 2) as f64, (r.bottom() - 4) as f64), Some(Action::Palette));
        // a short list is as tall as its rows, and no list has no rectangle at all
        c.palette = Some(Palette { items: vec!["LINE  L".into()], sel: 0, scroll: 0, note: String::new() });
        assert_eq!(palette_rows(&c), 1);
        c.palette = Some(Palette::default());
        assert!(palette_rect(&l, &c).is_none(), "an empty list must not draw an empty box");
    }

    #[test]
    fn document_tabs_show_only_with_a_second_drawing_and_shift_the_sheet_tabs() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        // one drawing: the band is exactly what it was before the tabs existed
        c.docs = vec![DocTab { title: "plan.dxf".into(), dirty: false }];
        assert_eq!(docs_width(&c), 0, "one drawing must not reserve tab space");
        assert!(doc_tab_rect(&l, &c, 0).is_none());
        let model = sheet_tab_rect(&l, &c, 0).expect("the Model tab");
        assert_eq!(model.x, l.tabs.x + PAD);

        // two: a tab each, with a close box, and the sheets move right
        c.docs = vec![DocTab { title: "plan.dxf".into(), dirty: false }, DocTab { title: "kitchen.dwg".into(), dirty: true }];
        let a = doc_tab_rect(&l, &c, 0).expect("tab 0");
        let b = doc_tab_rect(&l, &c, 1).expect("tab 1");
        assert_eq!(a.x, l.tabs.x + PAD);
        assert!(b.x >= a.right(), "the tabs overlap: {a:?} {b:?}");
        // the close box is inside its tab, and a click there closes rather than switches
        let x = doc_close_rect(&l, &c, 0).expect("close box");
        assert!(a.contains(x.x as f64 + 2.0, x.y as f64 + 2.0));
        assert_eq!(hit(&l, &c, (x.x + 2) as f64, (x.y + 2) as f64), Some(Action::DocClose(0)));
        assert_eq!(hit(&l, &c, (a.x + 3) as f64, (a.y + 3) as f64), Some(Action::DocTab(0)));
        assert_eq!(hit(&l, &c, (b.x + 3) as f64, (b.y + 3) as f64), Some(Action::DocTab(1)));
        // the sheets start after the drawings, without touching the last tab
        let moved = sheet_tab_rect(&l, &c, 0).expect("the Model tab");
        assert!(moved.x >= b.right(), "the sheets overlap the drawing tabs: {moved:?} {b:?}");
        assert!(moved.x > model.x, "the sheet tabs did not move out of the drawings' way");
        assert_eq!(moved.x, sheet_tabs_x(&l, &c));
    }

    #[test]
    fn a_layer_row_s_cells_are_reachable_and_the_name_is_not_one() {
        let l = layout(1024, 768, Metrics::default());
        let mut c = chrome();
        c.layers = (0..3)
            .map(|i| PanelRow {
                name: format!("L{i}"),
                rgb: 0x808080,
                off: false,
                current: i == 0,
                plot: true,
                locked: false,
                frozen: false,
                on: true,
            })
            .collect();
        for row in 0..3 {
            for cell in 0..DOCK_CELLS {
                let r = dock_cell_rect(&l, row, cell).expect("a cell");
                assert_eq!(hit(&l, &c, (r.x + 2) as f64, (r.y + 2) as f64), Some(Action::DockCell(row, cell)), "row {row} cell {cell}");
            }
            // the name area is still the row's action
            let name_x = (l.left.x + 40) as f64;
            let row_r = layer_row_rect(&l, row).expect("a row");
            assert_eq!(hit(&l, &c, name_x, (row_r.y + 6) as f64), Some(Action::Layer(row)));
        }
        // the cells sit inside their row and do not overlap each other
        let (a, b) = (dock_cell_rect(&l, 0, 0).expect("cell 0"), dock_cell_rect(&l, 0, 1).expect("cell 1"));
        assert!(a.right() <= b.x, "cells overlap: {a:?} {b:?}");
        let row = layer_row_rect(&l, 0).expect("row 0");
        assert!(dock_cell_rect(&l, 0, 3).expect("cell 3").right() <= row.right());
    }

    /// The toolbar is SerenityOS's: 24x24 buttons holding 16x16 icons, two pixels apart, all inside their band - and a
    /// point on one finds it, which is what the status row's label is built from (SER130).
    #[test]
    fn the_tool_strip_is_serenitys_toolbar() {
        let l = layout(1024, 768, Metrics::default());
        let c = chrome();
        let mut x = l.tools.x + PAD;
        for i in 0..c.tools.len() {
            let r = tool_rect(&l, &c, i).expect("a button");
            assert_eq!((r.w, r.h), (crate::icons::TOOLBAR_BUTTON, crate::icons::TOOLBAR_BUTTON), "button {i} is not 24x24");
            assert_eq!(r.x, x, "button {i} is not where the strip draws it");
            assert!(r.y >= l.tools.y && r.bottom() <= l.tools.bottom(), "button {i} leaves the band: {r:?}");
            // a click in the middle is that tool, and a point in the gap between two buttons is none of them
            let (cx, cy) = ((r.x + r.w / 2) as f64, (r.y + r.h / 2) as f64);
            assert_eq!(hit(&l, &c, cx, cy), Some(Action::Tool(i)), "the middle of button {i} is not its tool");
            assert_eq!(tool_at(&l, &c, cx, cy), Some(i));
            x += r.w + TOOL_GAP;
        }
        // outside any button: no tool
        assert_eq!(tool_at(&l, &c, (l.tools.x + 1) as f64, (l.tools.y + 1) as f64), None);
        // the band is as tall as a button plus its padding
        assert_eq!(l.tools.h, crate::icons::TOOLBAR_BUTTON + TOOL_PAD * 2);
    }

    /// A 640x480 window - the retro size the port is for - keeps every band, drops the title rather than drawing it
    /// over HELP, tightens the menu padding, and ends the status row before the version (SER131).
    #[test]
    fn a_small_window_fits_its_chrome() {
        for (w, h) in [(640, 480), (800, 600), (1024, 768)] {
            let l = layout(w, h, Metrics::default());
            let c = chrome();
            assert!(l.canvas.w > 0 && l.canvas.h > 0, "{w}x{h}: no drawing area");
            // the menus end inside the window, title or not
            let end = menu_titles_end(&l, &c);
            assert!(end <= l.menu.right(), "{w}x{h}: the menu titles run to {end}, past {}", l.menu.right());
            // and the title is drawn exactly when it has room after them
            let room = end + 8 + text_width_at(&c.title, MENU_TEXT) + PAD <= l.menu.right();
            assert_eq!(title_shown(&l, &c), room, "{w}x{h}: the title's decision disagrees with the room it has");
            // a menu title never overlaps its neighbour
            for i in 1..c.menus.len() {
                let (a, b) = (menu_title_rect(&l, &c, i - 1).expect("a"), menu_title_rect(&l, &c, i).expect("b"));
                assert!(a.right() <= b.x, "{w}x{h}: titles {i} overlap");
            }
            // the docks shrink but keep their contents' width, and the drawing gets the rest
            assert!(l.left.w >= 160, "{w}x{h}: the left dock is {} px, too narrow for its tabs", l.left.w);
            assert!(l.right.w >= 128, "{w}x{h}: the right dock is {} px", l.right.w);
            assert!(l.canvas.w >= w / 3, "{w}x{h}: the drawing is squeezed to {}", l.canvas.w);
            // when it is shown it starts after the menus (no overlap), and a roomy window always shows it
            if title_shown(&l, &c) {
                let tw = text_width_at(&c.title, MENU_TEXT);
                assert!(
                    l.menu.right() - tw - PAD >= end,
                    "{w}: the title starts at {} but the menus end at {end}",
                    l.menu.right() - tw - PAD
                );
            }
            if w >= 1024 {
                assert!(title_shown(&l, &c), "{w}: the title was dropped with room to spare");
            }
        }
    }

    /// The status row's controls are a tick cell and a label, and switching one on does not move anything (SER144): the
    /// old drawing put the "on" control in a full-width white well whose text sat one pixel lower than an "off" label,
    /// which read as a box overlaid on the row rather than a decision about it.
    #[test]
    fn a_status_toggle_is_a_cell_and_a_label_that_never_moves() {
        let l = layout(1024, 768, Metrics::default());
        let chrome = |on: bool| Chrome {
            toggles: vec![("Grid".into(), on), ("Ortho".into(), false), ("Polar".into(), on)],
            osnap: Some("all".into()),
            ..Chrome::default()
        };
        let off = chrome(false);
        let on = chrome(true);
        let mut last_right = 0;
        for i in 0..3 {
            let r = toggle_rect(&l, &off, i).expect("the toggle");
            let same = toggle_rect(&l, &on, i).expect("the toggle, on");
            assert_eq!(r, same, "toggle {i} moved when it was switched on");
            let cell = toggle_cell_rect(&l, &off, i).expect("the cell");
            assert!(
                cell.x >= r.x && cell.right() <= r.right() && cell.y >= r.y && cell.bottom() <= r.bottom(),
                "cell {cell:?} is not inside {r:?}"
            );
            assert_eq!(cell.w, TOGGLE_CELL);
            assert_eq!(cell.h, TOGGLE_CELL);
            // the label starts the same distance in for every control, so the row is one column grid
            assert!(r.x >= last_right, "control {i} overlaps the one before it");
            last_right = r.right() + 1;
        }
        // object snap is a control with a state in the same shape, after the last toggle
        let o = osnap_rect(&l, &off).expect("the osnap control");
        assert!(o.x > last_right - 1, "the osnap control overlaps the toggles");
        assert!(o.w > TOGGLE_CELL + TOGGLE_GAP, "the osnap control has no room for its label");
    }
}
