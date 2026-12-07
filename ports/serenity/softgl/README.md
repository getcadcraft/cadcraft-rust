# Software OpenGL on SerenityOS: the egui interface (ModelCraft included) in a LibGUI window

Status: **spike**, 2026-12-07. Not reviewed, not part of any release. It sits on top of the SerenityOS port branch
(`ports/serenity/`) and reuses its sysroot, toolchain alias, LibGUI shim and image scripts.

SerenityOS has no GPU API and its own LibGL has no shaders, so the 3D apps (ModelCraft, BimCraft, PartCraft) and the
egui interface they live in could not run there. This spike runs them on Mesa's software drivers:

```
egui interface (cc-ui-egui)  ->  wgpu (OpenGL backend)  ->  Mesa 25.0.7 OSMesa: llvmpipe, or softpipe
        ^  events                                                  |  frame read back
        +----------------  LibGUI shim (gui-shim/ccgui.cpp, unchanged)  <-+
```

## What is here

| Path | What |
|---|---|
| `apps/cadcraft-egui-serenity` | the window: shim events in, frames out (binary `cadcraft-egui`; SerenityOS only) |
| `crates/osmesa` | an OSMesa context handed to wgpu (`Adapter::new_external`), a reuse allocator for large blocks, call probes (`CC_GLDEBUG`, `CC_GLPROF`) |
| `apps/cadcraft-shot` | the headless tool also runs on SerenityOS now (`--model`, `demo3d`, …) |
| `crates/render` | 3D target without multisampling as a run-time choice; a lighter face shader (`set_lite`, off by default); the picture array has at least two layers |
| `crates/live`, `crates/recovery` | network and recovery-folder modules switched on for SerenityOS; a stand-in for LAN discovery |
| `ports/serenity/vendor/{wgpu,wgpu-core,wgpu-core-deps-windows-linux-android,libloading}` | published crates with SerenityOS added to their platform lists (4 lines) and `RTLD_*` values; `getrandom` now calls `arc4random_buf` (LibC has no `getentropy`) |
| `mesa-25.0.7-serenity.patch` | Mesa 25.0.7 for SerenityOS: 10 files (OS detection, thread and memstream fallbacks, the code-memory mapper for llvmpipe, a reuse pool in the aligned allocator, one include in `drm.h`) |
| `llvm-21.1.8-serenity.patch` | LLVM 21.1.8 as built here: SerenityOS's own `Toolchain/Patches/llvm/0002` and `0005`, the latter adapted to this version (three hunks placed by hand, eight functions added to its locale header) |
| `libcxx-build.sh`, `llvm-serenity-configure.sh`, `llvm-config-serenity`, `mesa-configure-llvm.sh`, `serenity-cross-llvm.ini` | the builds, as run. `@PORT@` stands for the port directory (`$HOME/cadcraft-port` in the port's own scripts) and `@SOFTGL@` for this directory: replace both before use |
| `tests/` | `gltri.c` (a triangle through OSMesa), `execmem.c` (which executable memory SerenityOS allows), `lptime.c` (OS primitives and per-call times), `alloctime.c` (cost of fresh large blocks) |

## Build order (on top of the port's sysroot and toolchain)

1. `libcxx-build.sh`: a static libc++ for the sysroot (it has headers only). LLVM 21.1.8 sources with `llvm-21.1.8-serenity.patch`.
2. `llvm-serenity-configure.sh`, then `ninja`: LLVM's libraries for SerenityOS (static, X86 only, no tools; the table generator is the host's LLVM 21). 2,094 steps.
3. Mesa 25.0.7 with `mesa-25.0.7-serenity.patch`; `mesa-configure-llvm.sh`, then `ninja`: one `libOSMesa.so.8` with llvmpipe and softpipe (60 MB stripped), needing `libc.so` and `libcxxrt.so`. Build tools: meson and Mako.
4. `CC_OSMESA_DIR=<dir of libOSMesa.so> CC_SERENITY_SYSROOT_LIB=<sysroot>/usr/lib ports/serenity/build.sh build -p cadcraft-egui-serenity -p cadcraft-shot`
5. Install `libOSMesa.so.8` (and `libcxxrt.so`) in `/usr/lib` of the image, the binaries anywhere; run `cadcraft-egui [--model|--hub|--sample|--new|--part] [--size WxH] [--frames-log]`.

Mesa picks llvmpipe; `GALLIUM_DRIVER=softpipe` selects the other. `LP_NUM_THREADS`, `CC_3D_LITE=0..3`, `CC_GL_MAX=3.3` are for experiments.

## Measured (QEMU/KVM guest, 2 virtual CPUs, SerenityOS `e70c5343` built with the port's recipe unless said otherwise)

| Test | softpipe | llvmpipe | llvmpipe + reuse of large blocks |
|---|---|---|---|
| 3D test scene (`cadcraft-shot demo3d --n 12`), 1280x800, one orbit frame, median | 1,268 ms | 146 ms | **29.5 ms** |
| the window, 900x560, whole frame, median | 456 ms | 99 ms | **35 ms** |

- The same Mesa and LLVM through the same OSMesa path on a Linux host: 25 to 30 ms for the 1280x800 frame.
- ModelCraft's picture in the guest differs from the Linux host's (same Mesa, softpipe) in 100 of 1,024,000 pixels by more than 2 %.
- Also run on a SerenityOS built with its own GNU toolchain (commit `7d522782c2` with local patches): llvmpipe 29.9 ms, the window starts.
- Driven over QMP in the window: hover, clicks, wheel zoom, middle-button orbit, typing. Not tested: resizing.

### Findings behind the code

- **Executable memory** (`tests/execmem.c`, default mounts): anonymous memory cannot be made executable (EINVAL), but a file or an anonymous file (`anon_create`) that was written and is then mapped read+execute runs, also at a chosen address. llvmpipe's generated code therefore goes through an anonymous file (the mapper in the Mesa patch); no `axallowed` mount is needed.
- **Fresh memory is expensive** (`tests/alloctime.c`): a fresh 4 MB block, touched and freed, cost 20.6 ms in the guest against 0.13 ms on the Linux host; refilling a mapped block 0.02 ms. Whether that is SerenityOS or the nested virtual machine used here is not measured. Hence the two reuse pools (`cc_osmesa::ReuseLarge`, and `os_serenity_malloc_aligned` in the Mesa patch).
- **wgpu 30.0.1 on OpenGL 3.3 drivers that offer `GL_ARB_compute_shader`** (softpipe): no texture units are assigned and every multi-texture draw is refused ("active samplers with a different type refer to the same texture image unit"). `crates/osmesa` hides that extension from wgpu below OpenGL 4.3.
- softpipe has no multisampling and needs `GL_FRAMEBUFFER_SRGB` switched on by whoever hands wgpu the context.
- OSMesa was removed in Mesa 25.1.0; 25.0.x is the last series that has it.

## Known gaps

- The four vendored wgpu-side crates are patched in for every platform through `[patch.crates-io]`; that should become SerenityOS-only or go upstream.
- No clipboard, no file dialogs, no Left/Right/Home/End (the shim does not forward them), no modifiers with the pointer.
- `cadcraft-egui` still imports LibGfx's rotated `draw_text` through the shim's text-run painter, which the egui interface never uses.
- The frame loop is `egui_kittest`'s harness, which allocates a texture and a buffer per frame; a purpose-built loop would not.
- Not tried on an unpatched SerenityOS.
