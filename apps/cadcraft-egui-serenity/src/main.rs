//! cadcraft-egui: the real CadCraft interface in a SerenityOS window (softgl spike).
//!
//!   cadcraft-egui [--model | --hub | --sample | --new | --part] [--size WxH] [--frames-log]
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
    use std::time::{Duration, Instant};

    use cc_ui_egui::{Params, UiApp};
    use egui_kittest::Harness;

    fn arg(args: &[String], k: &str) -> Option<String> {
        args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned()
    }

    struct Host {
        hs: Harness<'static, UiApp>,
        size: (usize, usize),
        /// the shim's button bits at the last pointer event (bit 0 primary, 1 secondary, 2 middle)
        buttons: i32,
        pos: egui::Pos2,
        frames: u64,
        log: bool,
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
    }

    impl cc_serenity_gui::App for Host {
        fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize) {
            if (width, height) != self.size {
                self.hs.set_size(egui::vec2(width as f32, height as f32));
                self.size = (width, height);
            }
            let t = Instant::now();
            self.hs.step();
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
                cc_serenity_gui::ffi::invalidate();
            }
        }

        fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32) {
            let none = egui::Modifiers::NONE;
            if kind == 3 {
                self.hs.event(egui::Event::PointerGone);
                cc_serenity_gui::ffi::invalidate();
                return;
            }
            let pos = egui::pos2(x as f32, y as f32);
            if pos != self.pos {
                self.hs.event(egui::Event::PointerMoved(pos));
                self.pos = pos;
            }
            // the shim reports the buttons held after the event; what changed is the press or the release
            let changed = buttons ^ self.buttons;
            for (bit, button) in [(1, egui::PointerButton::Primary), (2, egui::PointerButton::Secondary), (4, egui::PointerButton::Middle)]
            {
                if changed & bit != 0 {
                    self.hs.event(egui::Event::PointerButton { pos, button, pressed: buttons & bit != 0, modifiers: none });
                }
            }
            self.buttons = buttons;
            cc_serenity_gui::ffi::invalidate();
        }

        fn wheel(&mut self, dx: i32, dy: i32, x: f64, y: f64) {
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
                modifiers: egui::Modifiers::NONE,
            });
            cc_serenity_gui::ffi::invalidate();
        }

        /// The shim sends the key's ASCII code point when it has one (shift applied), else 0x1b Escape, '\n' Return,
        /// '\t' Tab, 0x7f Backspace/Delete, 0x10 Up, 0x11 Down. Nothing else reaches Rust yet (no Left/Right/Home/End).
        fn key(&mut self, key: i32, mods: i32) {
            let m = modifiers(mods);
            match key {
                0x1b => self.press(egui::Key::Escape, m),
                0x0a | 0x0d => self.press(egui::Key::Enter, m),
                0x09 => self.press(egui::Key::Tab, m),
                0x7f | 0x08 => self.press(egui::Key::Backspace, m),
                0x10 => self.press(egui::Key::ArrowUp, m),
                0x11 => self.press(egui::Key::ArrowDown, m),
                // Ctrl+letter arrives as the control character
                1..=26 => {
                    let letter = char::from(b'A' + (key as u8) - 1);
                    if let Some(k) = egui::Key::from_name(&letter.to_string()) {
                        self.press(k, egui::Modifiers { ctrl: true, command: true, ..m });
                    }
                }
                0x20..=0x7e => {
                    let c = char::from(key as u8);
                    if let Some(k) = egui::Key::from_name(&c.to_ascii_uppercase().to_string()) {
                        self.press(k, m);
                    }
                    if !m.ctrl && !m.alt {
                        self.hs.event(egui::Event::Text(c.to_string()));
                    }
                }
                _ => {}
            }
        }

        fn resize(&mut self, width: usize, height: usize) {
            self.hs.set_size(egui::vec2(width as f32, height as f32));
            self.size = (width, height);
        }
    }

    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let (w, h) = arg(&args, "--size")
            .and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))))
            .unwrap_or((1024, 640));
        // Mesa's softpipe has no multisampling; the lighter face shader is a choice (CC_3D_LITE=0..3)
        cc_render::mesh3d::set_multisampling(false);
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
        let start = if args.iter().any(|a| a == "--hub") {
            None
        } else if args.iter().any(|a| a == "--sample") {
            Some("file.sample")
        } else if args.iter().any(|a| a == "--new") {
            Some("file.new")
        } else if args.iter().any(|a| a == "--part") {
            Some("part.sample")
        } else {
            Some("view.model.sample") // ModelCraft with its sample model
        };
        if let Some(id) = start
            && let Err(e) = app.run(id, &Params::default())
        {
            eprintln!("cadcraft-egui: {id}: {e}");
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
        let host =
            Host { hs, size: (w, h), buttons: 0, pos: egui::pos2(-1.0, -1.0), frames: 0, log: args.iter().any(|a| a == "--frames-log") };
        cc_serenity_gui::ffi::run_app(host, "CadCraft", w as i32, h as i32)
    }
}
