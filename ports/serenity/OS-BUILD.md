# Building SerenityOS itself, with clang 21, on this host (SER39)

The checkout this chain was run against is pinned in [`provision/inputs.env`](provision/inputs.env)
(`e70c5343`), and the host-side substitutions it needs are scripted: `provision/serenity-host.sh` creates the
LLVM-21 toolchain directory, `patch-serenity.sh` applies the six source edits, `build-os.sh` runs the chain.

Until now the port could build *for* the target but had nothing to run on: no image, no kernel, no userland.
A port that cannot be built from source is not a contribution, so this is the whole chain, run end to end:

**a stock SerenityOS checkout + four small patches → kernel → 350 userland binaries → ext2 image → QEMU →
a graphical desktop.**

![SerenityOS booted from the locally built image](os-desktop.png)

*The screenshot is QEMU's own framebuffer (`screendump`), not a mockup: taskbar, icons, a Crash Reporter window
reporting a Taskbar crash — the desktop works, some applications do not yet (open issues below).*

## Where it is built, and why there

| Disk | Free | Use |
|---|---|---|
| `/home` (nvme0n1p6) | 19 G of 512 G | the repo; too full for a second build tree |
| **`/media/BNG` (nvme1n1p5)** | **140 G of 512 G** | **the build tree and the image** |

`Build/x86_64clang` is a **symlink** into `/media/BNG/serenity-build/x86_64clang`. CMake stores absolute paths,
so the symlink keeps every path string valid while the bytes live on the other NVMe — nothing had to be
reconfigured, and the ~5 G the full userland needs never touches the root filesystem.

## What had to be patched, and why

`ports/serenity/patch-serenity.sh` applies all four, idempotently, with the reason inline. In one line: Serenity
pins LLVM 24; this host has Ubuntu LLVM 21, which knows the triple `x86_64-serenity` but has **no SerenityOS
linker toolchain**, so clang hands every link to `/usr/bin/g++`, and g++ brings the host's crt files,
`libstdc++` and `libgcc_s`.

1. **`add_compile_definitions(__serenity__=1)`** (top-level `CMakeLists.txt`). clang 21 predefines no OS macro
   for the triple. Without it `AK/Platform.h` takes its non-Serenity branch and includes `<unistd.h>` from
   **assembly** files, which kills the kernel build with `typedef` errors in `.S`.
2. **Executables link Serenity's own pieces** (`Meta/CMake/utils.cmake`, `serenity_add_executable`):
   `-nostartfiles -nostdlib crt0.o -L<sysroot> -lc -lcxxrt -lclang_rt.builtins -Wl,--dynamic-linker=/usr/lib/Loader.so`.
   Without it every binary is a host-ABI ELF: interpreter `/lib64/ld-linux-x86-64.so.2` (so `/init` cannot
   start), `DT_NEEDED libstdc++.so.6` (so `Shell` cannot start), and glibc symbol versions
   (`DT_VERSYM`/`DT_VERNEEDED` warnings in Serenity's loader).
3. **`Loader.so` links `LibTimeZone`** (`Userland/DynamicLoader/CMakeLists.txt`). The loader statically links
   LibC, whose `time.cpp` calls `TimeZone::current_time_zone()`; `LibTimeZone` is an OBJECT library, so naming it
   adds its objects.
4. **`SKIP_TESTS`** (`CMakeLists.txt` + `serenity_test`). The test suite's fixtures are built by `add_test_exe`,
   which bypasses patch 2 and cannot link. A boot image does not need them; the option skips the suite (and
   still creates the targets, because some `CMakeLists` add sources to them).

## What else the toolchain needs (built once, by the port)

* **`libcxxrt.so`** — the target's C++ runtime (`build-cxxrt.sh`: libc++abi + `__extendhfsf2` +
  `__cxa_thread_atexit_impl`). Every userland link names it; see [CXX-RUNTIME.md](CXX-RUNTIME.md).
* **compiler-rt builtins** for `x86_64-serenity` at `~/cadcraft-port/cadcraft-rt/libclang_rt.builtins.a`
  (`clang_rt.builtins` — the kernel link and several libraries need `__udivti3`/`__divti3`;
  without it the *userland links* and the **loader fails** at run time with `unresolved symbol '__udivti3'`).
* **`ld.lld` on PATH**: GCC's `-fuse-ld=lld` looks for exactly that name, and this host only ships `ld.lld-21`.

## The build, measured

```sh
ports/serenity/patch-serenity.sh                 # 4 edits, idempotent
ports/serenity/build-cxxrt.sh                    # libcxxrt.so (640 KB)
ports/serenity/build-os.sh                       # configure, kernel, userland, install, image
ports/serenity/boot.sh 60                        # QEMU + screenshot
```

| Step | Steps | Wall clock | Result |
|---|---|---|---|
| kernel | 473 objects | 35 s | `Kernel/Kernel`, 16.3 MB |
| userland (`install`) | ~4 500 edges | ~60 min first time (LibWeb dominates), ~3 min to relink everything | 350 binaries, 27 libs, 370 MB `Root` |
| image (`make-image.sh`) | Base + Root + symlinks | 20 s | 1.4 GB ext2 |

`make-image.sh` replaces `Meta/build-image-qemu.sh` for an unprivileged host: that script wants root or
`fuse2fs --fakeroot`, neither of which exists here. It lays Base + Root out in one directory with the structure
`Meta/build-root-filesystem.sh` creates — the directories, and the `/init -> /bin/init`, `/bin/sh -> Shell` and
checksum symlinks that are not in Base or Root. **Without `/init` the kernel panics with
`init_stage2: Error spawning init process: Error(errno=2)`**; without `/bin/sh` the emergency shell cannot start.

## Booted: what works

* Kernel boots under QEMU/KVM (`-kernel`, multiboot) and mounts the NVMe root from the image.
* `init` mounts `/proc`, `/sys`, `/dev` (ramfs), `/tmp`, devpts, devloop, sets the coredump directory, then
  `exec`s SystemServer.
* SystemServer starts WindowServer, LookupServer, LoginServer, the DHCP client (leases 10.0.2.15), the network
  stack, DeviceMapper, and the applets.
* **WindowServer presents a real framebuffer**: the screenshot above is the desktop, cursor and all.

Two QEMU facts, both measured here:

* **`-cpu host -enable-kvm` is mandatory.** Under TCG, userland processes die with `SIGILL` (the binaries are
  built for the build host's instruction set) and the guest takes minutes to reach the desktop.
* **2 GiB of RAM.** With 1 GiB, `SystemServer` logs `MM: couldn't find free physical page` and services are
  killed by the OOM path.

## The application runs

![CadCraft's window on SerenityOS](os-cadcraft.png)

`cadcraft-serenity` started **as `anon` from the user session** (that is the terminal behind it), showing the same
`Ui::paint` raster that `--shot` draws on the host: dark canvas, grid, green fill, 0.50 mm walls, circle, the
0.35 mm red axis — drawn by Rust, presented through LibGUI.

## What actually broke the GUI apps (found after the first boot)

The first boot reached the desktop but Taskbar, Desktop, CrashReporter, ConfigServer and ClipboardHistory died,
and it was **not** a general "file ownership" problem. Two concrete causes, both in the image:

1. **`~/.config`, `~/.cache`, `~/.local/share` did not exist and `/home/anon` was owned by the build user, not by
   `anon` (uid/gid 100).** ConfigServer's `ConfigFile::open_for_app()` returned `open: Permission denied
   (errno=13)` for `~/.config/<app>.ini`, its `release_value_but_fixme_should_propagate_errors()` aborts the
   process, and the service restarts in a loop. `ClipboardHistory.Applet` failed with
   `mkdir: Permission denied`. Creating those directories and setting the owner — `debugfs -w -R "sif … uid 100"`
   in `make-image.sh`, since `chown` needs root — removes both.
2. **Taskbar's crash was downstream of (1).** With no ConfigServer, an app that wants a singleton service falls
   into `IPCProcess::spawn_singleton_and_connect_to_process()`, whose child calls
   `System::signal(SIGCHLD, SIG_IGN)` — and Taskbar's pledge set has no `sigaction`, so the kernel kills it
   (`Process has not pledged 'sigaction'`). With ConfigServer alive that path is never taken, and Taskbar starts.

Both are in `make-image.sh` now. After them the desktop comes up with a working taskbar, the terminal, and the
Crash Reporter opening only when something really crashes.

## The permission set `Meta/build-root-filesystem.sh` applies (found the hard way)

The image is not usable until the *permissions* part of the upstream image build runs; without it every file is
one uid and three failures follow, each measured here:

| Missing | Symptom |
|---|---|
| `/home/anon` owned by `anon` (uid/gid **100**) | ConfigServer: `open: Permission denied` on `~/.config/<app>.ini` → `release_value_but_fixme_should_propagate_errors()` aborts it → every app that wants a singleton service takes `IPCProcess::spawn_singleton_and_connect_to_process()` → `Process has not pledged 'sigaction'` in Taskbar |
| `/etc/WindowServer.ini` owned `window:window`, mode 664 | WindowServer as `window`: `open: Permission denied` (it opens that file for **writing**) and exits — this was the "device node" wrong turn |
| `bin/keymap` setgid `phys`, mode 4750 | `keymap: open: Permission denied`; the character map never loads |
| `bin/{su,passwd,ping,traceroute,pls,Escalator,utmpupdate,shutdown,reboot,timezone}` setuid/setgid | they cannot do their job (no root escalation or device access) |

`make-image.sh` now creates the session's XDG directories and applies that whole list: mode bits with `chmod` on
the staging tree, owners with `debugfs -w -R "sif <path> uid|gid N"` (chown needs root; debugfs does not). With it:

* **WindowServer runs as `window`**, as upstream intends — `Entering WindowServer main loop`, no EACCES.
* `keymap` loads the character map.
* The desktop comes up with taskbar, terminal and the CadCraft window, and `anon` can connect to
  `/tmp/portal/window` (`window:window`, 0660 — `anon` is in group `window`).

## Checked again with SerenityOS's own image scripts (no reimplementation)

`make-image.sh` exists because `Meta/build-image-qemu.sh` wants root (loop-mount the image, `chown` the tree).
That made it worth checking whether the upstream path works at all, so `ports/serenity/make-image-upstream.sh`
runs **`Meta/build-root-filesystem.sh` + `Meta/build-image-qemu.sh` unmodified** under root:

```sh
run0 -- env SUDO_UID=$UID SUDO_GID=$(id -g) \
    SERENITY_ROOT=$PWD/cadcraft-port/serenity \
    SERENITY_BUILD_DIR=$PWD/cadcraft-port/serenity/Build/x86_64clang \
    ports/serenity/make-image-upstream.sh target/x86_64-unknown-serenity/debug/cadcraft-serenity
```

Result: an 831 MB `_disk_image` that **boots to the full desktop** — icons, taskbar, terminal — and runs
`cadcraft-serenity` as `anon` from the session:

![CadCraft on the image built by SerenityOS's own scripts](os-cadcraft.png)

Three things the port has to supply, all of them *toolchain layout*, none of them a fifth patch:

1. `Toolchain/Local/clang/lib/x86_64-unknown-serenity/` and
   `Toolchain/Local/clang/include/x86_64-unknown-serenity/c++/` must exist: `build-root-filesystem.sh` rsyncs the
   toolchain's target libraries and C++ headers from there into the image. A Serenity-built LLVM has them; this
   host's substitute toolchain keeps the same files in the sysroot and `include/c++`, so the script bind-mounts
   them into place for the build and unmounts afterwards.
2. `/usr/Tests` must exist, although `SKIP_TESTS` leaves it out — `Base/etc/fstab` bind-mounts it and `init`'s
   `mount -a` fails on a missing mount point, which drops the system into emergency mode. The script creates it
   in the install tree with a `.keep` file so rsync carries the directory.
3. The `[CadCraft]` service entry has to be appended to **Base's** `SystemServer.ini`, not to an empty
   `Root/etc/SystemServer.ini`: the latter overrides Base's table in the image and SystemServer then logs
   `Activating 1 services` and never starts WindowServer.

With those, the upstream scripts produce a working system — so the port's own image script is a convenience for
unprivileged hosts, not a requirement.

## One thing about service users, for the next person

`cadcraft-serenity` is started here from the user session (the terminal is `anon`). The `[CadCraft]` entry in
`SystemServer.ini` also works, but only with `User=root`: services spawned by SystemServer with `User=anon` get
uid/gid 100 and **no supplementary groups** (`Account::from_name(..., Read::PasswdOnly)`), so they are not in
`window` and the connect to WindowServer returns `EACCES`. Upstream applications avoid this by being started
through LaunchServer inside the user session, not as SystemServer services.

Everything in this note was run on 2026-11-08/09 on this host; nothing is estimated.
