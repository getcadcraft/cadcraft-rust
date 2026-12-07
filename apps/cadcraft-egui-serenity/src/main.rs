//! cadcraft-egui: the real CadCraft interface in a SerenityOS window (softgl spike).
//!
//!   cadcraft-egui [<file>] [--hub | --sample | --model | --part | --new | --run ID[=NAME]]… [--size WxH] [--layout ID]
//!                 [--frames-log]
//!
//! With no argument it opens CadCraft Studio's start screen. A file opens in the app that reads it.
//!
//! The interface is the egui one the desktop and web builds use (every app, the 3D ones included). It is drawn by
//! wgpu on Mesa's off-screen software OpenGL (`cc-osmesa`), read back each frame, and shown by the LibGUI shim that
//! `cadcraft-serenity` already uses; the shim's pointer, wheel and key events become egui events.
//!
//! The frame loop is `egui_kittest`'s harness, the same engine `cadcraft-shot` drives headless: it owns the egui
//! context and the renderer, takes events, steps one frame and renders it. That keeps this host at one file.

// A fresh frame-sized block of memory is very expensive on SerenityOS (measured); keep large blocks for reuse.
#[cfg(target_os = "serenity")]
#[global_allocator]
static ALLOC: cc_osmesa::ReuseLarge = cc_osmesa::ReuseLarge;

#[cfg(not(target_os = "serenity"))]
fn main() {
    eprintln!("cadcraft-egui is the SerenityOS host of the egui interface; on this platform run the desktop app.");
}

#[cfg(target_os = "serenity")]
fn main() {
    std::process::exit(host::run());
}

#[cfg(target_os = "serenity")]
mod host {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use cc_serenity_gui::ffi;
    use cc_ui_egui::{ImportedFile, Params, Services, UiApp};
    use egui_kittest::Harness;

    fn arg(args: &[String], k: &str) -> Option<String> {
        args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned()
    }

    /// Set while the interface is running a frame. A command in that frame may open a LibGUI dialog, which runs the
    /// event loop again; the window's paint and input callbacks that arrive meanwhile must not touch the interface.
    static BUSY: AtomicBool = AtomicBool::new(false);

    struct Busy;
    impl Busy {
        fn enter() -> Option<Busy> {
            BUSY.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).ok().map(|_| Busy)
        }
    }
    impl Drop for Busy {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::Release);
        }
    }

    struct Host {
        hs: Harness<'static, UiApp>,
        size: (usize, usize),
        /// the shim's button bits at the last pointer event (bit 0 primary, 1 secondary, 2 middle)
        buttons: i32,
        pos: egui::Pos2,
        frames: u64,
        log: bool,
        started: Instant,
        mods_sent: egui::Modifiers,
    }

    fn modifiers(mods: i32) -> egui::Modifiers {
        egui::Modifiers { shift: mods & 1 != 0, ctrl: mods & 2 != 0, alt: mods & 4 != 0, mac_cmd: false, command: mods & 2 != 0 }
    }

    impl Host {
        fn press(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
            for pressed in [true, false] {
                self.hs.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
            }
        }

        /// Tell the interface which modifier keys are held (it reads them from the frame, not from each event).
        fn held(&mut self, m: egui::Modifiers) {
            if m != self.mods_sent {
                self.hs.event(egui::Event::ModifiersChanged(m));
                self.mods_sent = m;
            }
        }

        /// One interface frame, and what it hands to the desktop (text copied to the clipboard).
        fn step(&mut self) {
            // the harness is a test tool with a clock that jumps a quarter second per frame; clicks, double clicks,
            // tooltips and animations need the real one
            self.hs.input_mut().time = Some(self.started.elapsed().as_secs_f64());
            self.hs.step();
            for c in &self.hs.output().platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = c {
                    ffi::clipboard_set(text);
                }
            }
        }
    }

    impl cc_serenity_gui::App for Host {
        fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize) {
            // a dialog is open inside a frame: leave the last picture in the window's buffer
            let Some(_busy) = Busy::enter() else { return };
            if (width, height) != self.size {
                self.hs.set_size(egui::vec2(width as f32, height as f32));
                self.size = (width, height);
            }
            let t = Instant::now();
            self.step();
            let ui = t.elapsed();
            match self.hs.render() {
                Ok(img) if img.width() as usize == width && img.height() as usize == height => {
                    // RGBA bytes -> the shim's 0xAARRGGBB
                    for (dst, px) in pixels.iter_mut().zip(img.as_raw().chunks_exact(4)) {
                        *dst = 0xff00_0000 | (u32::from(px[0]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[2]);
                    }
                }
                Ok(img) => eprintln!("cadcraft-egui: frame is {}x{}, window is {width}x{height}", img.width(), img.height()),
                Err(e) => eprintln!("cadcraft-egui: render: {e}"),
            }
            self.frames += 1;
            if self.log {
                eprintln!(
                    "cadcraft-egui: frame {} {width}x{height}: interface {:.0} ms, whole frame {:.0} ms",
                    self.frames,
                    ui.as_secs_f64() * 1000.0,
                    t.elapsed().as_secs_f64() * 1000.0
                );
            }
            // egui wants another frame soon (an animation, work that landed): ask the window for one
            let again =
                self.hs.output().viewport_output.get(&egui::ViewportId::ROOT).is_some_and(|v| v.repaint_delay < Duration::from_millis(200));
            if again {
                ffi::invalidate();
            }
        }

        fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32) {
            let Some(_busy) = Busy::enter() else { return };
            let m = modifiers(ffi::pointer_mods());
            self.held(m);
            if kind == 3 {
                self.hs.event(egui::Event::PointerGone);
                ffi::invalidate();
                return;
            }
            let pos = egui::pos2(x as f32, y as f32);
            if pos != self.pos {
                self.hs.event(egui::Event::PointerMoved(pos));
                self.pos = pos;
            }
            // the shim reports the buttons held after the event; what changed is the press or the release
            let changed = buttons ^ self.buttons;
            if changed != 0 && std::env::var_os("CC_HOST_LOG").is_some() {
                eprintln!("cadcraft-egui: pointer kind {kind} at {x},{y}: buttons {} -> {buttons}", self.buttons);
            }
            for (bit, button) in [(1, egui::PointerButton::Primary), (2, egui::PointerButton::Secondary), (4, egui::PointerButton::Middle)]
            {
                if changed & bit != 0 {
                    self.hs.event(egui::Event::PointerButton { pos, button, pressed: buttons & bit != 0, modifiers: m });
                }
            }
            self.buttons = buttons;
            if changed != 0 {
                // a click can start a command that opens a dialog: run that frame here, in the event handler, where
                // LibGUI expects a dialog to be opened, not inside the paint that follows
                self.step();
            }
            ffi::invalidate();
        }

        fn wheel(&mut self, dx: i32, dy: i32, x: f64, y: f64) {
            let Some(_busy) = Busy::enter() else { return };
            let pos = egui::pos2(x as f32, y as f32);
            if pos != self.pos {
                self.hs.event(egui::Event::PointerMoved(pos));
                self.pos = pos;
            }
            // the shim counts notches, positive = right/down; egui's delta is the way the content moves
            self.hs.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(-(dx as f32), -(dy as f32)),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: modifiers(ffi::pointer_mods()),
            });
            ffi::invalidate();
        }

        /// The shim sends a key's ASCII code point when it has one (shift applied), 0x1b Escape, '\n' Return, '\t' Tab,
        /// 0x7f Backspace, 0x10 Up, 0x11 Down, and (asked for with `set_extended_keys`) 0x101 Left, 0x102 Right,
        /// 0x103 Home, 0x104 End, 0x105 PageUp, 0x106 PageDown, 0x107 Delete, 0x108 Insert, 0x111… F1…, and Ctrl+letter
        /// as the letter.
        fn key(&mut self, key: i32, mods: i32) {
            let Some(_busy) = Busy::enter() else { return };
            let m = modifiers(mods);
            self.held(m);
            let named = match key {
                0x1b => Some(egui::Key::Escape),
                0x0a | 0x0d => Some(egui::Key::Enter),
                0x09 => Some(egui::Key::Tab),
                0x7f | 0x08 => Some(egui::Key::Backspace),
                0x10 => Some(egui::Key::ArrowUp),
                0x11 => Some(egui::Key::ArrowDown),
                0x101 => Some(egui::Key::ArrowLeft),
                0x102 => Some(egui::Key::ArrowRight),
                0x103 => Some(egui::Key::Home),
                0x104 => Some(egui::Key::End),
                0x105 => Some(egui::Key::PageUp),
                0x106 => Some(egui::Key::PageDown),
                0x107 => Some(egui::Key::Delete),
                0x108 => Some(egui::Key::Insert),
                0x111..=0x11c => egui::Key::from_name(&format!("F{}", key - 0x110)),
                _ => None,
            };
            if let Some(k) = named {
                self.press(k, m);
            } else if (0x20..=0x7e).contains(&key) {
                let c = char::from(key as u8);
                match (m.ctrl, c.to_ascii_lowercase()) {
                    (true, 'c') => self.hs.event(egui::Event::Copy),
                    (true, 'x') => self.hs.event(egui::Event::Cut),
                    (true, 'v') => {
                        if let Some(text) = ffi::clipboard_get() {
                            self.hs.event(egui::Event::Paste(text));
                        }
                    }
                    _ => {
                        if let Some(k) = egui::Key::from_name(&c.to_ascii_uppercase().to_string()) {
                            self.press(k, m);
                        }
                        if !m.ctrl && !m.alt {
                            self.hs.event(egui::Event::Text(c.to_string()));
                        }
                    }
                }
            }
            // a key can start a command that opens a dialog (Ctrl+O, Enter on a button): run that frame here. The
            // shim reports no key releases, so the modifiers are held for this one frame and released in the next.
            self.step();
            self.held(egui::Modifiers::NONE);
        }

        fn resize(&mut self, width: usize, height: usize) {
            let Some(_busy) = Busy::enter() else { return };
            self.hs.set_size(egui::vec2(width as f32, height as f32));
            self.size = (width, height);
        }
    }

    // ---- files: LibGUI's own dialogs, then plain reads and writes (the desktop app's services, with its filters) ----

    const OPEN_EXTENSIONS: &str =
        ".dwg,.dxf,.las,.laz,.pts,.xyz,.modelcraft,.ifc,.skp,.obj,.glb,.gltf,.dae,.pdf,.csv,.txt,.xml,.landxml,.json";

    fn read_path(path: &Path) -> Result<ImportedFile, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dir = path.parent().map(|p| p.to_string_lossy().into_owned());
        std::fs::read(path).map(|bytes| ImportedFile { name, bytes, dir }).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn pick_open() -> Option<Result<ImportedFile, String>> {
        let picked = ffi::open_file_dialog_with("Open", "", OPEN_EXTENSIONS);
        if std::env::var_os("CC_HOST_LOG").is_some() {
            eprintln!("cadcraft-egui: open dialog -> {picked:?}");
        }
        let path = picked?;
        Some(read_path(Path::new(&path)))
    }

    /// A command's files. LibGUI's picker returns one file, so "several" gets one. Cancelled = an empty list.
    fn pick_files(kind: &str, _multiple: bool) -> Option<Vec<ImportedFile>> {
        let (title, extensions) = match kind {
            "pictures" => ("Pictures", ".png,.jpg,.jpeg"),
            "input" => ("CadCraft input styles", ".json"),
            "library" => ("Library items", ".json"),
            "mytools" => ("My tools", ".json"),
            "cuix" => ("CUIx", ".cuix"),
            "icon" => ("Icons", ".png,.svg"),
            "lisp" => ("LISP", ".lsp,.dcl,.fas,.vlx,.arx,.crx,.dbx,.dvb,.craft,.lua"),
            "ground" => ("Survey files", ".csv,.txt,.xyz,.pnezd,.dxf,.dwg,.las,.laz,.tif,.tiff,.asc"),
            "cloud" => ("Point clouds", ".las,.laz,.xyz,.pts"),
            "gis" => (
                "GIS files",
                ".shp,.shx,.dbf,.prj,.cpg,.zip,.geojson,.json,.gpkg,.kml,.kmz,.tif,.tiff,.png,.jpg,.jpeg,.pgw,.jgw,.tfw,.wld,.asc,.las,.laz,.dwg,.dxf",
            ),
            "prj" => (".prj", ".prj,.txt,.wkt"),
            "grid" => ("Grid shift files", ".gsb,.tif,.tiff"),
            _ => ("Drawings", ".dwg,.dxf"),
        };
        Some(ffi::open_file_dialog_with(title, "", extensions).and_then(|p| read_path(Path::new(&p)).ok()).into_iter().collect())
    }

    /// Save: LibGUI's save dialog with the suggested name, then the write (None = cancelled).
    fn save_file(name: &str, bytes: Vec<u8>) -> Result<Option<String>, String> {
        let Some(path) = ffi::save_file_dialog("Save", "", name) else {
            return Ok(None);
        };
        std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}"))?;
        Ok(Some(path))
    }

    fn list_dir(dir: &str) -> Result<Vec<(String, bool)>, String> {
        let mut out: Vec<(String, bool)> = std::fs::read_dir(dir)
            .map_err(|e| format!("{dir}: {e}"))?
            .filter_map(Result::ok)
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.file_type().is_ok_and(|t| t.is_dir())))
            .collect();
        out.sort();
        Ok(out)
    }

    /// "<xref>.dwg" in the drawing's folder, case-insensitively.
    fn read_xref(dir: &str, name: &str) -> Option<Vec<u8>> {
        let want = format!("{name}.dwg").to_lowercase();
        let entry = std::fs::read_dir(dir).ok()?.filter_map(Result::ok).find(|e| e.file_name().to_string_lossy().to_lowercase() == want)?;
        std::fs::read(entry.path()).ok()
    }

    /// Settings and recovery copies live under ~/.config/cadcraft, as on the other desktops.
    fn config_dir() -> Option<std::path::PathBuf> {
        Some(Path::new(&std::env::var_os("HOME")?).join(".config").join("cadcraft"))
    }

    fn services() -> Services {
        let recovery = config_dir().map(|d| match cc_recovery::dir::DirKv::open(&d.join("recovery")) {
            Ok(kv) => kv.into_service(),
            Err(e) => Box::new(move |_| Err(e.clone())) as cc_recovery::Service,
        });
        let store = config_dir()
            .and_then(|d| cc_recovery::dir::DirKv::open(&d.join("storage")).ok())
            .map(|kv| cc_ui_egui::SharedStore::new(kv.into_service()));
        Services {
            pick_open: Some(Box::new(pick_open)),
            pick_files: Some(Box::new(pick_files)),
            read_xref: Some(Box::new(read_xref)),
            save: Some(Box::new(save_file)),
            read_path: Some(Box::new(|p: &str| read_path(Path::new(p)))),
            list_dir: Some(Box::new(list_dir)),
            recovery,
            store,
            ..Default::default()
        }
    }

    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let (w, h) = arg(&args, "--size")
            .and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))))
            .unwrap_or((1024, 640));
        // without multisampling when the driver has none (softpipe); the lighter face shader is a choice (CC_3D_LITE=0..3)
        cc_render::mesh3d::set_lite(std::env::var("CC_3D_LITE").ok().and_then(|v| v.parse().ok()).unwrap_or(0));

        let limits = egui_wgpu::wgpu::Limits { max_texture_dimension_2d: 8192, ..egui_wgpu::wgpu::Limits::downlevel_webgl2_defaults() };
        let gl = match cc_osmesa::open(limits) {
            Ok(gl) => gl,
            Err(e) => {
                eprintln!("cadcraft-egui: software OpenGL: {e}");
                return 3;
            }
        };
        eprintln!("cadcraft-egui: OpenGL: {} · {}", gl.renderer, gl.version);
        cc_render::mesh3d::set_multisampling(false);
        let setup = egui_wgpu::WgpuSetup::Existing(egui_wgpu::WgpuSetupExisting {
            instance: gl.instance,
            adapter: gl.adapter,
            device: gl.device,
            queue: gl.queue,
        });
        let rs = egui_kittest::wgpu::create_render_state(setup, egui_wgpu::RendererOptions::PREDICTABLE);
        cc_ui_egui::install_gpu(&rs);
        let renderer = egui_kittest::wgpu::WgpuTestRenderer::from_render_state(rs);

        let mut app = UiApp::default();
        app.services = services();
        // the interface style: PRO-cad1 Ribbon, the released apps' default, unless --layout names another
        // ("standard" is the interface's own arrangement)
        app.set_layout(arg(&args, "--layout").as_deref().unwrap_or("pro-cad1"));
        // what to open: samples by flag, any UI command with --run, a file by its path; nothing = the start screen
        let mut k = 0;
        while let Some(a) = args.get(k) {
            let run = match a.as_str() {
                "--sample" => Some(("file.sample".to_string(), None)),
                "--model" => Some(("view.model.sample".to_string(), None)),
                "--part" => Some(("part.sample".to_string(), None)),
                "--new" => Some(("file.new".to_string(), None)),
                "--run" => {
                    k += 1;
                    args.get(k).map(|v| v.split_once('=').map_or((v.clone(), None), |(id, name)| (id.to_string(), Some(name.to_string()))))
                }
                "--size" | "--layout" => {
                    k += 1;
                    None
                }
                f if !f.starts_with("--") => {
                    match read_path(Path::new(f)) {
                        Ok(file) => app.open_file(&file),
                        Err(e) => eprintln!("cadcraft-egui: {e}"),
                    }
                    None
                }
                _ => None,
            };
            if let Some((id, name)) = run
                && let Err(e) = app.run(&id, &Params { name, ..Default::default() })
            {
                eprintln!("cadcraft-egui: {id}: {e}");
            }
            k += 1;
        }
        if let Some(e) = &app.error {
            eprintln!("cadcraft-egui: {e}");
        }
        let hs = Harness::builder()
            .with_size(egui::vec2(w as f32, h as f32))
            .with_pixels_per_point(1.0)
            .allow_missing_glyphs()
            // the harness is a test tool: its accessibility check panics on any unnamed widget (CadCraft has one)
            .with_accessibility_check(false)
            .renderer(renderer)
            .build_ui_state(
                |ui, app: &mut UiApp| {
                    let full = ui.ctx().content_rect();
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(full));
                    app.ui(&mut child);
                },
                app,
            );
        let host = Host {
            hs,
            size: (w, h),
            buttons: 0,
            pos: egui::pos2(-1.0, -1.0),
            frames: 0,
            log: args.iter().any(|a| a == "--frames-log"),
            started: Instant::now(),
            mods_sent: egui::Modifiers::NONE,
        };
        ffi::set_extended_keys(true);
        ffi::run_app(host, "CadCraft", w as i32, h as i32)
    }
}
