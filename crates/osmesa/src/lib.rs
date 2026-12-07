//! A wgpu device on Mesa's off-screen software OpenGL.
//!
//! OSMesa gives an OpenGL 3.3 core context that draws into memory and needs no display system, no EGL and no GPU.
//! wgpu's OpenGL backend takes such a context through `Adapter::new_external`. The context is current on the thread
//! that calls [`open`], and stays so: every wgpu call must come from that thread.
#![allow(unsafe_code)]
// no OSMesa on the web: there this crate is empty
#![cfg(not(target_arch = "wasm32"))]

use std::ffi::{CStr, CString, c_char, c_int, c_void};

mod debug;
mod reuse;
pub use reuse::ReuseLarge;

unsafe extern "C" {
    fn OSMesaCreateContextAttribs(attribs: *const c_int, share: *mut c_void) -> *mut c_void;
    fn OSMesaMakeCurrent(ctx: *mut c_void, buffer: *mut c_void, ty: u32, width: c_int, height: c_int) -> u8;
    fn OSMesaGetProcAddress(name: *const c_char) -> *const c_void;
}
const OSMESA_RGBA: c_int = 0x1908;
const OSMESA_FORMAT: c_int = 0x22;
const OSMESA_DEPTH_BITS: c_int = 0x30;
const OSMESA_PROFILE: c_int = 0x33;
const OSMESA_CORE_PROFILE: c_int = 0x34;
const OSMESA_CONTEXT_MAJOR_VERSION: c_int = 0x36;
const OSMESA_CONTEXT_MINOR_VERSION: c_int = 0x37;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_RENDERER: u32 = 0x1F01;
const GL_VERSION: u32 = 0x1F02;
const GL_FRAMEBUFFER_SRGB: u32 = 0x8DB9;

/// The device and what it runs on.
#[derive(Debug)]
pub struct Gl {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// `GL_RENDERER`, e.g. "softpipe" or "llvmpipe (LLVM …)".
    pub renderer: String,
    /// `GL_VERSION`.
    pub version: String,
}

static REAL_GET_STRINGI: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// `glGetStringi` as wgpu sees it on a context below OpenGL 4.3: the driver's answers, except that
/// `GL_ARB_compute_shader` reads as a name wgpu does not know.
unsafe extern "C" fn get_stringi_without_compute(name: u32, index: u32) -> *const c_char {
    const GL_EXTENSIONS: u32 = 0x1F03;
    // SAFETY: REAL_GET_STRINGI holds glGetStringi, stored before wgpu could call this; the types are that call's.
    let s = unsafe {
        let real: unsafe extern "C" fn(u32, u32) -> *const c_char =
            std::mem::transmute(REAL_GET_STRINGI.load(std::sync::atomic::Ordering::Relaxed));
        real(name, index)
    };
    // SAFETY: a non-null answer of glGetStringi is a NUL-terminated string owned by the driver.
    if name == GL_EXTENSIONS && !s.is_null() && unsafe { CStr::from_ptr(s) }.to_bytes() == b"GL_ARB_compute_shader" {
        return c"GL_CC_not_offered_below_gl43".as_ptr();
    }
    s
}

fn gl_string(name: u32) -> String {
    type GetString = unsafe extern "C" fn(u32) -> *const c_char;
    let f = unsafe { OSMesaGetProcAddress(c"glGetString".as_ptr()) };
    if f.is_null() {
        return String::new();
    }
    // SAFETY: OSMesa returned the address of glGetString, whose C signature this is; a context is current.
    let s = unsafe { std::mem::transmute::<*const c_void, GetString>(f)(name) };
    if s.is_null() { String::new() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() }
}

/// Make an OSMesa context current on this thread and open a wgpu device on it. `limits` is what the caller would
/// ask of any OpenGL device (egui asks for `downlevel_webgl2_defaults` with 8192 px textures).
pub fn open(limits: wgpu::Limits) -> Result<Gl, String> {
    // the highest core version the driver has: llvmpipe 4.5, softpipe 3.3
    let mut ctx = std::ptr::null_mut();
    let mut core = (0, 0);
    // CC_GL_MAX=3.3 holds a better driver to the lower version (for comparing the two code paths in wgpu)
    let cap = std::env::var("CC_GL_MAX")
        .ok()
        .and_then(|v| v.split_once('.').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
        .unwrap_or((9, 9));
    for (major, minor) in [(4, 5), (4, 3), (3, 3)] {
        if (major, minor) > cap {
            continue;
        }
        let attribs = [
            OSMESA_FORMAT,
            OSMESA_RGBA,
            OSMESA_DEPTH_BITS,
            24,
            OSMESA_PROFILE,
            OSMESA_CORE_PROFILE,
            OSMESA_CONTEXT_MAJOR_VERSION,
            major,
            OSMESA_CONTEXT_MINOR_VERSION,
            minor,
            0,
        ];
        // SAFETY: a zero-terminated attribute list, no share context.
        ctx = unsafe { OSMesaCreateContextAttribs(attribs.as_ptr(), std::ptr::null_mut()) };
        if !ctx.is_null() {
            core = (major, minor);
            break;
        }
    }
    if ctx.is_null() {
        return Err("OSMesaCreateContextAttribs failed (no OpenGL 3.3 core context)".to_string());
    }
    // OSMesa wants a default framebuffer in our memory; wgpu draws into its own textures, so a small one that
    // lives as long as the process is enough.
    let (w, h) = (64, 64);
    let window: &'static mut [u8] = Box::leak(vec![0u8; w * h * 4].into_boxed_slice());
    // SAFETY: `window` is w*h RGBA bytes and is never freed.
    if unsafe { OSMesaMakeCurrent(ctx, window.as_mut_ptr().cast(), GL_UNSIGNED_BYTE, w as c_int, h as c_int) } == 0 {
        return Err("OSMesaMakeCurrent failed".to_string());
    }
    let (renderer, version) = (gl_string(GL_RENDERER), gl_string(GL_VERSION));
    // Desktop OpenGL writes sRGB targets linearly unless this is on (OpenGL ES always encodes). wgpu's EGL path
    // switches it on itself; a context handed over from outside has to arrive with it on, or sRGB targets (the 3D
    // view) come out too dark.
    let enable = unsafe { OSMesaGetProcAddress(c"glEnable".as_ptr()) };
    if !enable.is_null() {
        // SAFETY: the address of glEnable, called with its C signature on the context's thread.
        unsafe { std::mem::transmute::<*const c_void, unsafe extern "C" fn(u32)>(enable)(GL_FRAMEBUFFER_SRGB) };
    }
    // Below OpenGL 4.3 a driver may still offer GL_ARB_compute_shader (Mesa's softpipe does, in its 3.3 context).
    // wgpu 30 takes that to mean shaders can carry their own texture-unit numbers (a GLSL 4.20 feature), writes
    // GLSL 3.30 without them, and assigns none: every texture of a shader lands on unit 0 and the driver refuses
    // the draw (measured: "active samplers with a different type refer to the same texture image unit"). Compute
    // shaders are not usable from GLSL 3.30 anyway, so wgpu is not told about the extension there.
    // what the driver actually gave (OSMesa may give more than was asked): "4.5 (Core Profile) Mesa …"
    let actual = version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .take(2)
        .map(|p| p.parse::<i32>().unwrap_or(0))
        .collect::<Vec<_>>();
    let core = if actual.len() == 2 { (actual[0], actual[1]) } else { core };
    let hide_compute = core < (4, 3);
    let watch = std::env::var_os("CC_GLDEBUG").is_some();
    let profile = std::env::var_os("CC_GLPROF").is_some();
    // SAFETY: the context made current above stays current on this thread for the life of the process.
    let exposed = unsafe {
        wgpu::hal::gles::Adapter::new_external(
            |name| match CString::new(name) {
                Ok(c) => {
                    let real = OSMesaGetProcAddress(c.as_ptr());
                    if hide_compute && name == "glGetStringi" && !real.is_null() {
                        REAL_GET_STRINGI.store(real as usize, std::sync::atomic::Ordering::Relaxed);
                        return get_stringi_without_compute as *const c_void;
                    }
                    if profile {
                        debug::prof::hook(name, real)
                    } else if watch {
                        debug::hook(name, real)
                    } else {
                        real
                    }
                }
                Err(_) => std::ptr::null(),
            },
            wgpu::GlBackendOptions::default(),
        )
    }
    .ok_or("wgpu's OpenGL backend refused the OSMesa context")?;
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::empty();
    // no validation of indirect calls: it needs compute shaders, which OpenGL 3.3 (softpipe) does not have
    desc.flags = wgpu::InstanceFlags::empty();
    let instance = wgpu::Instance::new(desc);
    // SAFETY: `exposed` came from this backend, for the context that is current.
    let adapter = unsafe { instance.create_adapter_from_hal::<wgpu::hal::api::Gles>(exposed) };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("cc osmesa device"),
        required_limits: limits,
        ..Default::default()
    }))
    .map_err(|e| format!("request_device: {e}"))?;
    Ok(Gl { instance, adapter, device, queue, renderer, version })
}

/// std's `Backtrace::create` names two unwinder entry points the SerenityOS sysroot (no unwinder; panics abort)
/// does not have. A captured backtrace is empty there.
#[cfg(target_os = "serenity")]
mod unwind_stubs {
    use std::ffi::c_void;
    #[unsafe(no_mangle)]
    pub extern "C" fn _Unwind_GetCFA(_context: *mut c_void) -> usize {
        0
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn _Unwind_FindEnclosingFunction(_pc: *mut c_void) -> *mut c_void {
        std::ptr::null_mut()
    }
}
