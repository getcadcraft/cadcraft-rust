# SerenityOS in a CadCraft release

Last updated 2026-12-07. Measured numbers are from a QEMU/KVM guest on the build machine; see `softgl/README.md`.

## What happens to the SerenityOS port when a release is cut

One command on a machine that has been set up once (below):

```sh
ports/serenity/release.sh 0.14.0
```

It does, from the tagged tree:

1. builds the two SerenityOS programs: `cadcraft-egui` (CadCraft Studio: all eight apps, 2D and 3D) and
   `cadcraft-serenity` (the CadCraft-only window);
2. packages them with the software OpenGL (`libOSMesa.so.8`) and the C++ runtime (`libcxxrt.so`) as
   `dist/cadcraft-serenity-<version>-x86_64-serenity.tar.gz` (about 64 MB) plus its `.sha256` and the SerenityOS
   port recipe `cadcraft-serenity-<version>-port.tar.gz`;
3. installs the package into a copy of each test image, boots it, starts each program and takes a screenshot;
4. prints the files to publish. It uploads nothing: publishing is done by hand, on the owner's word.

Per release, only the Rust programs are rebuilt (a release-profile build of `cadcraft-egui` took 93 s here). The
SerenityOS sysroot, the Rust toolchain, libc++, LLVM and Mesa are rebuilt only when one of the pins below changes.

A SerenityOS user updates by installing the new package over the old one (`install.sh` as root inside SerenityOS,
`install-into-image.sh` from a host, or the port recipe). Settings and recovery copies are in `~/.config/cadcraft`
and are not touched.

## What we use (the pins)

| Thing | Pin | Where it is set |
|---|---|---|
| SerenityOS | commit `e70c5343579db8c952c6092e16610e6886dadb24`, built with the port's recipe (clang 21) | `provision/inputs.env`, `OS-BUILD.md` |
| Rust | `nightly-2026-11-07` (rustc 1.101.0-nightly c980177d8) with the std patch | `provision/toolchain/` |
| C/C++ compiler and LLVM | clang, lld, LLVM 21.1.8 (Ubuntu `llvm-toolchain-21`) | `provision/inputs.env`, `softgl/build.sh` |
| OpenGL | Mesa 25.0.7 (the last series with OSMesa), llvmpipe and softpipe, with `softgl/mesa-25.0.7-serenity.patch` | `softgl/build.sh` |
| libc++ and LLVM for the target | LLVM 21.1.8 with `softgl/llvm-21.1.8-serenity.patch` | `softgl/build.sh` |
| libc (Rust crate) | the published 0.2.191 plus a SerenityOS module | `vendor/libc/SERENITY.md` |
| wgpu | 30.0.1, with SerenityOS added to its platform lists | `vendor/wgpu*`, `vendor/libloading` |

SerenityOS has no releases and no stable interface between commits, so "supported" means "tested". Tested:

| System | all-apps window | CadCraft-only window |
|---|---|---|
| `e70c5343`, the port's recipe (clang 21), with the LibGfx rotated-text patch | runs | runs |
| `e70c5343`, the port's recipe, **without** the LibGfx patch | runs | does not load (it imports the patched function) |
| `7d522782c2` with local patches, built with SerenityOS's own GNU toolchain | runs | runs (that image has the LibGfx patch) |

Not tested: SerenityOS built from an unmodified checkout with its own toolchain, and any other commit.

## Setting a machine up (once)

1. The port's own environment: `provision/README.md` (Rust toolchain, C++ runtime), `OS-BUILD.md` (the sysroot,
   kernel and image). Needs clang/lld/llvm 21, cmake, ninja, qemu with KVM.
2. `softgl/build.sh` (needs meson and Python's mako): libc++, LLVM and Mesa for the target. Here: LLVM 2,094 build
   steps in 474 s at 8 jobs, Mesa about half a minute.
3. Test images for step 3 of the release: by default the image and kernel from the OS build; add others with
   `TEST_IMAGES`.

The release workflow file of the original pull request is not in the tree. If the SerenityOS build is to run from CI,
it needs a self-hosted runner set up as above; `release.sh` is what such a job would call.

## What the all-apps window can and cannot do today

Measured in the guest: all eight apps open (CadCraft, BimCraft, ModelCraft, CivilCraft, DetailCraft, PartCraft from
their samples; MarkupCraft and TakeoffCraft on a PDF); open and save through SerenityOS's file dialogs; clipboard;
mouse, wheel, middle-button orbit; text entry with Home/End/arrows; resizing. Frame time on llvmpipe: a median of
35 ms in a 900x560 window.

Not there yet: picking several files at once and picking a folder (LibGUI's picker returns one file), "Open to
print", key releases (modifiers are seen per key press), "Render a picture" and co-editing are untested, large
models are untested, and the frame loop is still the test harness (`egui_kittest`).
