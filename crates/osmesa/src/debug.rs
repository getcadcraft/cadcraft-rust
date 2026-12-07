//! A draw-call probe (CC_GLDEBUG=1): when an indexed draw fails, say which program it was, what the driver's own
//! validation says about it, and which texture unit each of its samplers points at. wgpu does not ask OpenGL for
//! errors itself, so without this a refused draw is silent.
use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::OSMesaGetProcAddress;

static REAL_DRAW: AtomicUsize = AtomicUsize::new(0);
static REPORTS: AtomicUsize = AtomicUsize::new(0);

type Draw = unsafe extern "C" fn(u32, c_int, u32, *const c_void, c_int);

pub(crate) fn proc(name: &str) -> *const c_void {
    let c = CString::new(name).unwrap_or_default();
    // SAFETY: a zero-terminated name; OSMesa returns null for a name it does not have.
    unsafe { OSMesaGetProcAddress(c.as_ptr()) }
}

/// The address wgpu gets for `name`: ours for the one call we watch, OSMesa's own otherwise.
pub(crate) fn hook(name: &str, real: *const c_void) -> *const c_void {
    if name == "glDrawElementsInstanced" && !real.is_null() {
        REAL_DRAW.store(real as usize, Ordering::Relaxed);
        return draw as *const c_void;
    }
    real
}

unsafe extern "C" fn draw(mode: u32, count: c_int, ty: u32, indices: *const c_void, instances: c_int) {
    // SAFETY: REAL_DRAW holds glDrawElementsInstanced, set before wgpu could call this; the types are that call's.
    unsafe {
        let real: Draw = std::mem::transmute::<usize, Draw>(REAL_DRAW.load(Ordering::Relaxed));
        let get_error: unsafe extern "C" fn() -> u32 = std::mem::transmute(proc("glGetError"));
        while get_error() != 0 {}
        real(mode, count, ty, indices, instances);
        let e = get_error();
        if e != 0 && REPORTS.fetch_add(1, Ordering::Relaxed) < 4 {
            report(e, count, instances);
        }
    }
}

unsafe fn report(error: u32, count: c_int, instances: c_int) {
    // SAFETY: each address is the named OpenGL 3.3 entry point, called with its C signature on the context's thread.
    unsafe {
        let get_int: unsafe extern "C" fn(u32, *mut c_int) = std::mem::transmute(proc("glGetIntegerv"));
        let validate: unsafe extern "C" fn(u32) = std::mem::transmute(proc("glValidateProgram"));
        let get_prog: unsafe extern "C" fn(u32, u32, *mut c_int) = std::mem::transmute(proc("glGetProgramiv"));
        let info_log: unsafe extern "C" fn(u32, c_int, *mut c_int, *mut c_char) = std::mem::transmute(proc("glGetProgramInfoLog"));
        let active: unsafe extern "C" fn(u32, u32, c_int, *mut c_int, *mut c_int, *mut u32, *mut c_char) =
            std::mem::transmute(proc("glGetActiveUniform"));
        let location: unsafe extern "C" fn(u32, *const c_char) -> c_int = std::mem::transmute(proc("glGetUniformLocation"));
        let get_uniform: unsafe extern "C" fn(u32, c_int, *mut c_int) = std::mem::transmute(proc("glGetUniformiv"));
        let (mut program, mut vao, mut fbo) = (0, 0, 0);
        get_int(0x8B8D, &mut program); // GL_CURRENT_PROGRAM
        get_int(0x85B5, &mut vao); // GL_VERTEX_ARRAY_BINDING
        get_int(0x8CA6, &mut fbo); // GL_DRAW_FRAMEBUFFER_BINDING
        eprintln!(
            "[gl] draw refused: error 0x{error:04X}, {count} indices x {instances}, program {program}, vertex array {vao}, framebuffer {fbo}"
        );
        let program = program as u32;
        validate(program);
        let mut buf = [0 as c_char; 1024];
        let mut len = 0;
        info_log(program, 1023, &mut len, buf.as_mut_ptr());
        let text: Vec<u8> = buf[..len.clamp(0, 1023) as usize].iter().map(|c| *c as u8).collect();
        eprintln!("[gl]   validation: {}", String::from_utf8_lossy(&text).trim());
        let mut n = 0;
        get_prog(program, 0x8B86, &mut n); // GL_ACTIVE_UNIFORMS
        for i in 0..n.max(0) as u32 {
            let (mut size, mut ty, mut len) = (0, 0u32, 0);
            let mut name = [0 as c_char; 256];
            active(program, i, 255, &mut len, &mut size, &mut ty, name.as_mut_ptr());
            // sampler types only: 0x8B5E sampler2D … 0x8DD8, shadow and array kinds included
            if !(0x8B5D..=0x8B62).contains(&ty) && !(0x8DC0..=0x8DD8).contains(&ty) {
                continue;
            }
            let loc = location(program, name.as_ptr());
            let mut unit = -1;
            if loc >= 0 {
                get_uniform(program, loc, &mut unit);
            }
            let text: Vec<u8> = name[..len.clamp(0, 255) as usize].iter().map(|c| *c as u8).collect();
            eprintln!("[gl]   sampler {} type 0x{ty:04X} -> texture unit {unit}", String::from_utf8_lossy(&text));
        }
    }
}

/// A call profile (CC_GLPROF=1): time spent inside each OpenGL call that can do real work, by name, printed and reset
/// at every glReadPixels (once per frame read back). Software drivers do their work inside these calls (llvmpipe
/// mostly where it flushes), so this is where a frame's time goes.
pub(crate) mod prof {
    use std::ffi::{c_int, c_void};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    /// Calls with at most six integer or pointer arguments and no floating-point ones: on x86-64 those travel in six
    /// registers, so one wrapper shape forwards any of them.
    const SIMPLE: [&str; 30] = [
        "glDrawElementsInstanced",
        "glDrawArraysInstanced",
        "glDrawArrays",
        "glDrawElements",
        "glDrawElementsInstancedBaseVertex",
        "glDrawArraysInstancedBaseInstance",
        "glClear",
        "glFlush",
        "glFinish",
        "glFenceSync",
        "glClientWaitSync",
        "glBindFramebuffer",
        "glFramebufferTexture2D",
        "glInvalidateFramebuffer",
        "glBufferData",
        "glBufferSubData",
        "glBufferStorage",
        "glMapBufferRange",
        "glUnmapBuffer",
        "glGetBufferSubData",
        "glCopyBufferSubData",
        "glTexStorage2D",
        "glTexStorage3D",
        "glGenerateMipmap",
        "glDeleteTextures",
        "glDeleteBuffers",
        "glDeleteFramebuffers",
        "glBindTexture",
        "glUseProgram",
        "glBindVertexArray",
    ];
    const EXTRA: [&str; 4] = ["glReadPixels", "glBlitFramebuffer", "glDrawElementsInstancedBaseVertexBaseInstance", "glTexSubImage2D"];
    const N: usize = 34;
    static REAL: [AtomicUsize; N] = [const { AtomicUsize::new(0) }; N];
    static TABLE: Mutex<[(u32, u128); N]> = Mutex::new([(0, 0); N]);
    static FRAME_START: Mutex<Option<Instant>> = Mutex::new(None);

    fn name(i: usize) -> &'static str {
        if i < SIMPLE.len() { SIMPLE[i] } else { EXTRA[i - SIMPLE.len()] }
    }

    fn note(i: usize, t: Instant) {
        let ns = t.elapsed().as_nanos();
        if let Ok(mut m) = TABLE.lock() {
            m[i].0 += 1;
            m[i].1 += ns;
        }
    }

    unsafe extern "C" fn simple<const I: usize>(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
        let t = Instant::now();
        // SAFETY: REAL[I] holds SIMPLE[I], whose arguments all travel in these six registers (see SIMPLE).
        let r = unsafe {
            let real: unsafe extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize =
                std::mem::transmute(REAL[I].load(Ordering::Relaxed));
            real(a, b, c, d, e, f)
        };
        note(I, t);
        r
    }

    macro_rules! simple_table {
        ($($i:literal)*) => { [$(simple::<$i> as *const c_void),*] };
    }

    pub(crate) fn hook(n: &str, real: *const c_void) -> *const c_void {
        if real.is_null() {
            return real;
        }
        if let Some(i) = SIMPLE.iter().position(|s| *s == n) {
            REAL[i].store(real as usize, Ordering::Relaxed);
            let table: [*const c_void; 30] = simple_table!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29);
            return table[i];
        }
        if let Some(j) = EXTRA.iter().position(|s| *s == n) {
            REAL[SIMPLE.len() + j].store(real as usize, Ordering::Relaxed);
            return match j {
                0 => read as *const c_void,
                1 => blit as *const c_void,
                2 => deibvbi as *const c_void,
                _ => tex_sub as *const c_void,
            };
        }
        real
    }

    fn real<T: Copy>(i: usize) -> T {
        let a = REAL[i].load(Ordering::Relaxed);
        // SAFETY: T is the C function type of name(i), whose address `hook` stored.
        unsafe { std::mem::transmute_copy::<usize, T>(&a) }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe extern "C" fn blit(a: c_int, b: c_int, c: c_int, d: c_int, e: c_int, f: c_int, g: c_int, h: c_int, mask: u32, filter: u32) {
        let t = Instant::now();
        unsafe {
            real::<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int, u32, u32)>(31)(
                a, b, c, d, e, f, g, h, mask, filter,
            )
        };
        note(31, t);
    }
    unsafe extern "C" fn deibvbi(mode: u32, count: c_int, ty: u32, idx: *const c_void, n: c_int, base: c_int, first: u32) {
        let t = Instant::now();
        unsafe {
            real::<unsafe extern "C" fn(u32, c_int, u32, *const c_void, c_int, c_int, u32)>(32)(mode, count, ty, idx, n, base, first)
        };
        note(32, t);
    }
    #[allow(clippy::too_many_arguments)]
    unsafe extern "C" fn tex_sub(
        target: u32,
        level: c_int,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        format: u32,
        ty: u32,
        px: *const c_void,
    ) {
        let t = Instant::now();
        unsafe {
            real::<unsafe extern "C" fn(u32, c_int, c_int, c_int, c_int, c_int, u32, u32, *const c_void)>(33)(
                target, level, x, y, w, h, format, ty, px,
            )
        };
        note(33, t);
    }
    unsafe extern "C" fn read(x: c_int, y: c_int, w: c_int, h: c_int, format: u32, ty: u32, out: *mut c_void) {
        let t = Instant::now();
        unsafe { real::<unsafe extern "C" fn(c_int, c_int, c_int, c_int, u32, u32, *mut c_void)>(30)(x, y, w, h, format, ty, out) };
        note(30, t);
        let since = FRAME_START.lock().ok().and_then(|mut f| f.replace(Instant::now())).map(|s| s.elapsed().as_secs_f64() * 1000.0);
        if let Ok(mut m) = TABLE.lock() {
            let total: u128 = m.iter().map(|v| v.1).sum();
            eprintln!(
                "[glprof] frame: {:.1} ms inside the timed OpenGL calls; {:.1} ms since the last read-back",
                total as f64 / 1e6,
                since.unwrap_or(0.0)
            );
            let mut rows: Vec<(usize, u32, u128)> = m.iter().enumerate().map(|(i, v)| (i, v.0, v.1)).filter(|r| r.2 >= 200_000).collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.2));
            for (i, calls, ns) in rows {
                eprintln!("[glprof]   {}: {calls} calls, {:.1} ms", name(i), ns as f64 / 1e6);
            }
            *m = [(0, 0); N];
        }
    }
}
