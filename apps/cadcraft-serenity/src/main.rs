//! cadcraft-serenity — CadCraft's SerenityOS frontend, rung 3.
//!
//!   cadcraft-serenity [<drawing.dwg|.dxf|.json>] [--demo] [--size WxH] [--shot out.ppm] [--space N]
//!
//! With a path it opens that drawing through the engine (`docs` -> `cc_cad::Doc` -> `DisplayCache`) and shows the
//! model space; `--space N` picks a layout. With no path and no `--demo` it starts a **new, empty drawing**, i.e. the
//! application as a person launches it: the chrome's bands, the start panel and an empty canvas to draw on. `--demo`
//! keeps the bare demo viewer (the built-in scene with no document and no chrome), which is what the rung-2/3
//! screenshots show.
//!
//! On SerenityOS it opens one LibGUI window: drag pans, the wheel zooms, `F` fits, `Tab` cycles spaces.
//! On any other host there is no window (LibGUI does not exist there), so `--shot` renders the *same* frames
//! the window would show to a PPM file — which is how the pixels are checked in CI without a SerenityOS machine.
//!
//! Rung 3 draws lines, fills and texts. Images, sheets, the tool set and the command palette are later rungs; the
//! list with what each needs is in `ports/serenity/README.md`.

#[cfg(test)]
mod fixtures;
mod host;
mod load;
mod session;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut width: usize = 1200;
    let mut height: usize = 800;
    let mut shot: Option<String> = None;
    let mut title: Option<String> = None;
    let mut file: Option<String> = None;
    let mut space: Option<usize> = None;
    let mut demo = false;
    let mut timing = false;
    let mut save: Option<String> = None;
    let mut panel = false;
    let mut chrome = true;
    let mut open_menu: Option<usize> = None;
    let mut ribbon: Option<usize> = None;
    let mut presentation: Option<cc_serenity_gui::chrome::Presentation> = None;
    let mut dock: Option<usize> = None;
    let mut no_welcome = false;
    let mut select_first = false;
    let mut select_kind: Option<String> = None;
    let mut rotated_text = true;
    let mut open_dialog: Option<&'static str> = None;
    let mut find_text: Option<String> = None;
    let mut typed_line: Option<String> = None;
    let mut new_drawing = false;
    let mut also_open: Vec<String> = Vec::new();
    let mut layer_flags: Vec<(String, String)> = Vec::new();
    let mut panes: Option<String> = None;
    let mut dock_row: Option<String> = None;
    let mut select_after: Option<String> = None;
    let mut hover_tool: Option<usize> = None;
    let mut plot_dialog: Option<usize> = None;
    let mut hide_docks = false;
    let mut plot_window: Option<String> = None;
    let mut icon_out: Option<String> = None;
    let mut dock_act: Option<String> = None;
    let mut status_toggles: Vec<String> = Vec::new();
    let mut write_icons: Option<String> = None;
    let mut plot_paper: Option<usize> = None;
    let mut plot_portrait = false;
    let mut plot_scale: Option<usize> = None;
    let mut lasso = false;
    let mut lasso_path: Option<String> = None;
    let mut attach_picture: Option<String> = None;
    let mut after_open_cmds: Vec<String> = Vec::new();
    let mut dump: Option<String> = None;
    let mut osnap_preset: Option<String> = None;
    let mut set_property: Option<(String, String)> = None;
    let mut cmds: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg: &str = args.get(i).map(String::as_str).unwrap_or("");
        match arg {
            "--size" => {
                if let Some((w, h)) = args.get(i + 1).and_then(|v| v.split_once('x')) {
                    width = w.parse().unwrap_or(width).clamp(64, 8192);
                    height = h.parse().unwrap_or(height).clamp(64, 8192);
                }
                i += 2;
            }
            "--shot" => {
                shot = args.get(i + 1).cloned();
                i += 2;
            }
            "--title" => {
                title = args.get(i + 1).cloned();
                i += 2;
            }
            "--space" => {
                space = args.get(i + 1).and_then(|v| v.parse().ok());
                i += 2;
            }
            "--demo" => {
                demo = true;
                i += 1;
            }
            "--timing" => {
                timing = true;
                i += 1;
            }
            "--save" => {
                save = args.get(i + 1).cloned();
                i += 2;
            }
            "--set" => {
                // `--set Layer=FURN`: change a property of the selection the way the panel does, for a screenshot
                if let Some(spec) = args.get(i + 1) {
                    let (k, v) = spec.split_once('=').unwrap_or((spec.as_str(), ""));
                    set_property = Some((k.to_string(), v.to_string()));
                }
                i += 2;
            }
            "--osnap" => {
                // the object-snap preset at startup (`--osnap end,mid`): a screenshot cannot reliably find the status
                // row's control in screen coordinates, and the label is the point of the screenshot
                osnap_preset = args.get(i + 1).cloned();
                i += 2;
            }
            "--dump" => {
                // write what the reader made of the drawing (type and layer per object) to a file, so the host's read
                // and the target's can be compared: `--dump <path>`
                dump = args.get(i + 1).cloned();
                i += 2;
            }
            "--plot-dialog" => {
                // open the Plot dialog, optionally on an area: `--plot-dialog 1` shows the Extents preview (SER133)
                plot_dialog = args.get(i + 1).and_then(|a| a.parse::<usize>().ok());
                i += 2;
            }
            "--plot-paper" => {
                // the paper a model area plots on, by index into the engine's PAPERS (SER137)
                plot_paper = args.get(i + 1).and_then(|a| a.parse::<usize>().ok());
                i += 2;
            }
            "--plot-scale" => {
                // the Plot dialog's Scale row by index (0 = Fit), SER141
                plot_scale = args.get(i + 1).and_then(|a| a.parse::<usize>().ok());
                i += 2;
            }
            "--plot-portrait" => {
                plot_portrait = true;
                i += 1;
            }
            "--write-icons" => {
                // write the app icon's PNGs into a directory (SER138): the files /res/icons takes
                write_icons = args.get(i + 1).cloned();
                i += 2;
            }
            "--status-toggle" => {
                // click one of the status row's toggles by name, for a screenshot (SER143): `--status-toggle Polar`
                status_toggles.push(args.get(i + 1).cloned().unwrap_or_default());
                i += 2;
            }
            "--dock-act" => {
                // a dock action for a screenshot: `new` | `rename` | `delete` on the Layers tab (SER139)
                dock_act = args.get(i + 1).cloned();
                i += 2;
            }
            "--icon" => {
                // write the app icon (16 and 32, scaled) as a PPM for the README's screenshot
                icon_out = args.get(i + 1).cloned();
                i += 2;
            }
            "--plot-window" => {
                // the Window plot area's rectangle in world units, for a screenshot: "minX,minY,maxX,maxY"
                plot_window = args.get(i + 1).cloned();
                i += 2;
            }
            "--no-docks" => {
                // collapse both docks: the drawing takes their 200 + 190 px (SER134)
                hide_docks = true;
                i += 1;
            }
            "--lasso" => {
                // freehand selection on, as the status row's Lasso toggle does (SER132)
                lasso = true;
                i += 1;
            }
            "--after-open-cmd" => {
                // a command for the tab `--also-open` leaves on screen (`SER147`): `--cmd` runs before the open, so a
                // screenshot of a paste into the second tab needs this hook
                if let Some(c) = args.get(i + 1) {
                    after_open_cmds.push(c.clone());
                }
                i += 2;
            }
            "--attach-picture" => {
                // place a PNG / JPEG on the drawing (`SER146`): the picker cannot be clicked from a screenshot
                if let Some(c) = args.get(i + 1) {
                    attach_picture = Some(c.clone());
                }
                i += 2;
            }
            "--lasso-path" => {
                // a lasso in progress, for a screenshot: "x,y x,y ..." in window pixels, as the pointer would drag it
                lasso_path = args.get(i + 1).cloned();
                i += 2;
            }
            "--hover-tool" => {
                // name tool button `i` in the status row, as the pointer would: for a screenshot of the toolbar
                hover_tool = args.get(i + 1).and_then(|a| a.parse::<usize>().ok());
                i += 2;
            }
            "--select-after" => {
                // select the first object of this type after the commands have run: `--select-after insert` shows an
                // insert's Properties (its block and its attributes) in a screenshot
                select_after = args.get(i + 1).cloned();
                i += 2;
            }
            "--dock-row" => {
                // activate a row of the open dock tab, as a click does: `--dock-row B1` on the Blocks tab inserts B1
                dock_row = args.get(i + 1).cloned();
                i += 2;
            }
            "--panes" => {
                // split the drawing area at startup: `--panes 2v` (VPORTS in the engine does the same at runtime)
                panes = args.get(i + 1).cloned();
                i += 2;
            }
            "--layer-flag" => {
                // set a layer flag for a screenshot or a script: `--layer-flag WALLS:locked` (repeatable). The flag is
                // toggled, exactly as a click on that cell in the layer table does it
                if let Some(spec) = args.get(i + 1)
                    && let Some((name, key)) = spec.split_once(':')
                {
                    layer_flags.push((name.to_string(), key.to_string()));
                }
                i += 2;
            }
            "--also-open" => {
                // open another drawing beside the one on the command line: a repeatable `--also-open <path>`
                if let Some(p) = args.get(i + 1) {
                    also_open.push(p.clone());
                }
                i += 2;
            }
            "--new-drawing" => {
                // File > New after the commands have run: with `--cmd` edits before it, the unsaved-work question shows
                new_drawing = true;
                i += 1;
            }
            "--type" => {
                // type a line without submitting it: the command line's suggestion list is showing, for a screenshot
                typed_line = args.get(i + 1).cloned();
                i += 2;
            }
            "--find-text" => {
                // seed the Find dialog's "Find" field, so a screenshot shows hits instead of an empty form
                find_text = args.get(i + 1).cloned();
                i += 2;
            }
            "--dialog" => {
                // show a modal in a screenshot: `--shot` cannot click a menu
                open_dialog = match args.get(i + 1).map(|s| s.as_str()) {
                    Some("settings") => Some("settings"),
                    Some("plot") => Some("plot"),
                    Some("help") => Some("help"),
                    Some("qs") => Some("qs"),
                    Some("find") => Some("find"),
                    _ => None,
                };
                i += 2;
            }
            "--no-rotated-text" => {
                // a build against a stock SerenityOS painter cannot turn a glyph: keep rotated labels on the bitmap face
                rotated_text = false;
                i += 1;
            }
            "--select-first" => {
                // an optional type: `--select-first text`
                if let Some(kind) = args.get(i + 1).filter(|a| !a.starts_with("--")) {
                    select_kind = Some(kind.clone());
                    i += 1;
                }
                // show the properties panel with a real selection, for a screenshot
                select_first = true;
                i += 1;
            }
            "--ribbon" => {
                // which ribbon tab is open, for a screenshot (`--shot` cannot click it)
                ribbon = args.get(i + 1).and_then(|v| v.parse().ok());
                i += 2;
            }
            "--presentation" => {
                // S8b: the workspace presentation, for a screenshot or a script. The app defaults to the classic
                // workspace; `--presentation ribbon` shows the ribbon without clicking Settings.
                presentation = match args.get(i + 1).map(|s| s.as_str()) {
                    Some("ribbon") => Some(cc_serenity_gui::chrome::Presentation::Ribbon),
                    Some("classic") => Some(cc_serenity_gui::chrome::Presentation::Classic),
                    _ => None,
                };
                i += 2;
            }
            "--no-welcome" => {
                // the start panel covers half the canvas; a screenshot of what is behind it says so explicitly
                no_welcome = true;
                i += 1;
            }
            "--dock" => {
                // which left-dock tab is open, for a screenshot: layers, blocks or sheets
                dock = match args.get(i + 1).map(|s| s.as_str()) {
                    Some("blocks") => Some(1),
                    Some("sheets") => Some(2),
                    Some("layers") => Some(0),
                    _ => None,
                };
                i += 2;
            }
            "--open-menu" => {
                // show a drop-down in a screenshot: `--shot` cannot click the menu bar
                open_menu = args.get(i + 1).and_then(|v| v.parse().ok());
                i += 2;
            }
            "--no-chrome" => {
                // draw the drawing over the whole window: the shape the rung-3 screenshots have
                chrome = false;
                i += 1;
            }
            "--panel" => {
                // show the layers panel from the start: the same thing Ctrl+L does, for screenshots and tests
                panel = true;
                i += 1;
            }
            "--cmd" => {
                if let Some(c) = args.get(i + 1) {
                    // one command line per flag; quoting stays the shell's business
                    cmds.push(c.clone());
                }
                i += 2;
            }
            "" => i += 1,
            other if other.starts_with('-') => {
                eprintln!("cadcraft-serenity: unknown argument `{other}`");
                return ExitCode::from(2);
            }
            other => {
                if file.is_some() {
                    eprintln!("cadcraft-serenity: one drawing at a time (already opening {})", file.as_deref().unwrap_or(""));
                    return ExitCode::from(2);
                }
                file = Some(other.to_string());
                i += 1;
            }
        }
    }

    if !cmds.is_empty() && file.is_none() {
        eprintln!("cadcraft-serenity: --cmd needs a drawing to run it on");
        return ExitCode::from(2);
    }

    let started = std::time::Instant::now();
    let mut opened: Option<cc_cad::Doc> = None;
    let scene = match (&file, demo) {
        (Some(path), _) => match load::load_both(path) {
            Ok((doc, drawing)) => {
                if drawable(&drawing) == 0 {
                    eprintln!("cadcraft-serenity: {path} has nothing to draw");
                    return ExitCode::from(1);
                }
                let scene = scene_of(drawing.clone(), space);
                opened = Some(doc);
                scene
            }
            Err(e) => {
                eprintln!("cadcraft-serenity: {e}");
                return ExitCode::from(1);
            }
        },
        // No drawing named and no `--demo`: start the way the application starts - a new, empty drawing, so the window
        // comes up with its chrome and the start panel rather than as the bare viewer. The viewer is still one flag
        // away (`--demo`), and it is what the rung-2/3 screenshots and the README show.
        (None, false) => {
            // the session's first read fills the empty scene from the document, so nothing is built here
            opened = Some(cc_cad::Doc::default());
            cc_serenity_gui::Scene::default()
        }
        (None, true) => cc_serenity_gui::demo_scene(),
    };
    let loaded = started.elapsed();
    let built = std::time::Instant::now();
    let ui = cc_serenity_gui::Ui::new(scene);
    let served = built.elapsed();
    if timing {
        eprintln!(
            "timing: load+import {:?}, geometry {:?}, {} segments",
            loaded,
            served,
            ui.scene.spaces.iter().map(|s| s.geometry.segments()).sum::<u64>()
        );
    }

    // The engine owns a loaded document; the demo scene has no document to command. Both paths end up in the
    // same two places: a frame for `--shot`, or the window.
    // one owner for the two shapes the app can be: an engine-backed session (a loaded drawing) or the plain
    // viewer (the demo scene, which has no document to command)
    let mut target = match opened {
        Some(doc) => Target::Session(Box::new(session::Session::new(doc, ui))),
        None => Target::Viewer(Box::new(ui)),
    };
    if let Target::Session(sess) = &mut target {
        sess.debug_clicks = timing;
        // `--save <file>`; without it, Ctrl+S saves beside the drawing that was opened (same name, other format)
        let save_path = save.or_else(|| file.as_deref().map(sibling_save_name));
        sess.set_save_path(save_path);
        if panel {
            sess.show_layers();
        }
        sess.set_bare(!chrome);
        if let Some(n) = open_menu {
            sess.open_menu(n);
        }
        if let Some(n) = ribbon {
            sess.open_ribbon(n);
        }
        if let Some(p) = presentation {
            sess.set_presentation(p);
        }
        if no_welcome {
            sess.dismiss_welcome();
        }
        if let Some(n) = dock {
            sess.open_dock(n);
        }
        if select_first {
            sess.select_first_of(select_kind.as_deref());
        }
        if !rotated_text {
            cc_serenity_gui::text::set_recording_rotated(false);
        }
        if let Some(want) = &osnap_preset
            && !sess.set_snap_preset(want)
        {
            eprintln!("cadcraft-serenity: unknown --osnap {want} (all, end,mid, end, off)");
        }
        match open_dialog {
            Some("settings") => sess.open_settings(),
            Some("plot") => sess.open_plot(),
            Some("help") => sess.open_help(),
            Some("qs") => sess.open_qs(),
            Some("find") => sess.open_find(),
            _ => {}
        }
        if let Some((label, value)) = &set_property
            && let Err(e) = sess.set_property(label, value)
        {
            eprintln!("--set {label}: {e}");
        }
        if let Some(t) = &typed_line {
            sess.type_line(t);
        }
        if let Some(t) = &find_text
            && !sess.set_find_text(t)
        {
            eprintln!("cadcraft-serenity: --find-text needs the Find dialog (--dialog find)");
        }
        if let Some(i) = plot_scale {
            sess.set_plot_scale(i);
        }
        if let Some(i) = plot_paper {
            sess.set_plot_paper(i, plot_portrait);
        } else if plot_portrait {
            sess.set_plot_paper(usize::MAX, true);
        }
        for name in &status_toggles {
            sess.toggle_status(name);
        }
        if let Some(what) = &dock_act {
            sess.dock_action(what);
        }
        if let Some(dir) = &write_icons
            && let Err(e) = sess.write_app_icons(dir)
        {
            eprintln!("write-icons: {e}");
        }
        if let Some(path) = &icon_out
            && let Err(e) = sess.dump_icon(path)
        {
            eprintln!("icon: {e}");
        }
        if let Some(path) = &dump {
            sess.dump_entities(path);
        }
        if let Some(layout) = &panes {
            sess.set_panes_layout(layout);
        }
        for (name, key) in &layer_flags {
            sess.toggle_layer_flag_named(name, key);
        }
        for c in &cmds {
            sess.command(c);
        }
        if let Some(path) = &attach_picture
            && let Err(e) = sess.attach_picture(path)
        {
            eprintln!("--attach-picture {path}: {e}");
        }
        if hide_docks {
            sess.toggle_dock("left");
            sess.toggle_dock("right");
        }
        if let Some(spec) = &plot_window {
            let n: Vec<f64> = spec.split(',').filter_map(|v| v.trim().parse::<f64>().ok()).collect();
            if n.len() == 4 {
                sess.set_plot_window_bounds(cc_cad_geom::geom::Bounds { min_x: n[0], min_y: n[1], max_x: n[2], max_y: n[3] });
            }
        }
        if let Some(area) = plot_dialog {
            sess.open_plot_dialog(area);
        }
        if lasso {
            sess.set_lasso(true);
        }
        if let Some(path) = &lasso_path {
            sess.show_lasso_path(path);
        }
        if let Some(i) = hover_tool {
            sess.hover_tool(i);
        }
        if let Some(kind) = &select_after {
            sess.select_first_of(Some(kind));
        }
        // the dock-row hook belongs with the others that come after the commands: the row it names (a block, a sheet)
        // is made by them, so it cannot run first
        if let Some(name) = &dock_row
            && let Some(n) = dock
        {
            sess.open_dock(n);
            sess.activate_dock_row(name);
        }
        // after the commands, so `--cmd` edits land in the drawing named on the command line, not in a tab opened
        // beside it
        for p in &also_open {
            if let Err(e) = sess.open_in_tab(p) {
                eprintln!("--also-open {p}: {e}");
            }
        }
        if new_drawing {
            sess.request_new();
        }
        // and the commands that belong to the tab the open (or the New) leaves on screen
        for c in &after_open_cmds {
            sess.command(c);
        }
        if timing {
            // `--timing` is also the diagnostic switch: what the arguments parsed to, and what the engine says now
            eprintln!("cmds {cmds:?} -> status {:?}", sess.status());
        }
    }

    match shot {
        Some(path) => match &mut target {
            Target::Session(sess) => render_shot_session(sess, width, height, &path, timing),
            Target::Viewer(ui) => {
                // the viewer owns the Ui; render_shot takes it by value, so take it out
                let ui = core::mem::replace(ui, Box::new(cc_serenity_gui::Ui::new(cc_serenity_gui::Scene::default())));
                render_shot(*ui, width, height, &path, timing)
            }
        },
        None => match target {
            Target::Session(sess) => open_window(*sess, title, width, height),
            Target::Viewer(ui) => open_window(*ui, title, width, height),
        },
    }
}

/// Where a drawing opened as `path` saves by default: same name, `.dwg` beside it. Refusing to invent a name would be
/// worse than picking one: Ctrl+S has to do *something* when the window was opened with a file.
fn sibling_save_name(path: &str) -> String {
    let stem = path.rsplit_once('.').map(|(s, _)| s).unwrap_or(path);
    format!("{stem}-edited.dwg")
}

/// What the app is driving: a drawing with the engine behind it, or the built-in demo scene.
enum Target {
    Session(Box<session::Session>),
    Viewer(Box<cc_serenity_gui::Ui>),
}

/// Hand an `App` to the window and wait for it to close (SerenityOS), or say why there is no window (host).
fn open_window<A: cc_serenity_gui::App + 'static>(app: A, title: Option<String>, width: usize, height: usize) -> ExitCode {
    #[cfg(target_os = "serenity")]
    {
        let title = title.unwrap_or_else(|| "CadCraft".to_string());
        let code = cc_serenity_gui::ffi::run_app(app, &title, width as i32, height as i32);
        ExitCode::from(u8::try_from(code.clamp(0, 255)).unwrap_or(1))
    }
    #[cfg(not(target_os = "serenity"))]
    {
        let _ = (app, title, width, height);
        eprintln!("cadcraft-serenity: no window outside SerenityOS — use --shot <out.ppm> to render a frame");
        ExitCode::from(1)
    }
}

/// The number of drawable primitives in a drawing (segments, fill vertices, texts), to catch an empty import.
fn drawable(dr: &cc_drawing::Drawing) -> usize {
    dr.spaces
        .iter()
        .map(|s| {
            let geo = cc_render::build_geometry(s);
            usize::try_from(geo.segments()).unwrap_or(usize::MAX)
                + usize::try_from(geo.fill_vertices()).unwrap_or(usize::MAX)
                + s.batches.iter().map(|b| b.texts.len()).sum::<usize>()
        })
        .sum()
}

/// A drawing -> the window's scene. `space` picks a layout by index; the model space is always index 0.
fn scene_of(dr: cc_drawing::Drawing, space: Option<usize>) -> cc_serenity_gui::Scene {
    let mut scene = cc_serenity_gui::Scene::from_drawing(&dr);
    if let Some(n) = space {
        scene.select(n);
    }
    scene
}

/// Render one frame of an engine-backed session (the window's own path, including the engine's status line).
fn render_shot_session(sess: &mut session::Session, width: usize, height: usize, path: &str, timing: bool) -> ExitCode {
    let paint_at = std::time::Instant::now();
    let mut pixels = vec![0u32; width.saturating_mul(height)];
    sess.paint_frame(&mut pixels, width, height);
    let painted = paint_at.elapsed();
    write_ppm(pixels, width, height, path, painted, timing)
}

/// Render one frame to a binary PPM (P6). The frame is built exactly as the window builds it — same `Ui`,
/// same `paint` — so this is a rendering check, not a second implementation.
fn render_shot(mut ui: cc_serenity_gui::Ui, width: usize, height: usize, path: &str, timing: bool) -> ExitCode {
    let paint_at = std::time::Instant::now();
    let mut pixels = vec![0u32; width.saturating_mul(height)];
    ui.paint(&mut pixels, width, height);
    let painted = paint_at.elapsed();
    write_ppm(pixels, width, height, path, painted, timing)
}

/// The PPM the checks read, from a frame that was already painted.
fn write_ppm(pixels: Vec<u32>, width: usize, height: usize, path: &str, painted: std::time::Duration, timing: bool) -> ExitCode {
    let encode_at = std::time::Instant::now();
    let header = format!("P6\n{width} {height}\n255\n");
    let mut out = vec![0u8; header.len() + pixels.len() * 3];
    out[..header.len()].copy_from_slice(header.as_bytes());
    // one 3-byte chunk per pixel, with no capacity check per byte: the per-byte push loop it replaces measured 16-18 ms
    // on the target, this measures 14-15 (write alone: 4). The rest is the debug profile this image is built with.
    let (triples, _) = out[header.len()..].as_chunks_mut::<3>();
    for (chunk, p) in triples.iter_mut().zip(&pixels) {
        let p = *p;
        chunk[0] = ((p >> 16) & 0xFF) as u8;
        chunk[1] = ((p >> 8) & 0xFF) as u8;
        chunk[2] = (p & 0xFF) as u8;
    }
    // encode and write apart: on the target the write was the whole 18-20 ms and the encode is a few, which is worth
    // knowing before anyone optimises the loop
    let encoded = encode_at.elapsed();
    let write_at = std::time::Instant::now();
    match std::fs::write(path, &out) {
        Ok(()) => {
            if timing {
                eprintln!("timing: paint {:?}, encode {:?}, write {:?}", painted, encoded, write_at.elapsed());
            }
            println!("wrote {path} ({width}x{height})");
        }
        Err(e) => {
            eprintln!("cadcraft-serenity: cannot write {path}: {e}");
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}
