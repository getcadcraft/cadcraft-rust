# Triage: "the VM is extremely sluggish, opening an app hangs"

Written 2026-11-07 for a VM that runs SerenityOS + the CadCraft Studio shell. The symptoms (whole OS slow, app
launch appears to hang) are the classic signature of the two fallbacks below, and **rebuilding does not change
either one.** Check them before rebuilding.

## 0. What "half a core" means (and does not mean)

A VM that idles at ~0.1 core and uses ~0.5 under load is behaving normally: that is **demand**, not a cap. Do not
read it as throttling. What matters instead is **how much work one guest core does per second**:

- under `-accel tcg`, every guest instruction is emulated on the host, so a "0.5 core" of guest work represents a
  small fraction of a real core's throughput — and the number will look modest while the wall clock crawls;
- a single-threaded JS engine saturates one vCPU, so extra vCPUs do not help; more `-smp` is not the lever;
- and SerenityOS itself is not a multiprocessor platform in practice — the project points people at cross-compiling
  from the host rather than building on the OS, and the tree says so for at least one architecture
  (`Documentation/RISC-V.md`: "SMP (multi-core) is currently not supported"). Treat one guest core as the budget and
  optimise work done per core; `-smp 2` in `run.py` does not buy throughput.
- the same workload on `-accel kvm` is a different machine.

So the useful measurements are *time*, not occupancy: how long a trivial page takes to appear, then the Studio hub,
then the app — in the same VM, with `-accel kvm` and with `tcg`.

## 1. The accelerator falls back to `tcg` silently

`Meta/run.py`:

```python
@arguments_generator(prefix="-accel")
def accelerator_arguments(self):
    return self.qemu_kind.value if self.virtualization_support and (self.qemu_kind is not None) else "tcg"
```

and

```python
config.virtualization_support = (config.qemu_kind in [QEMUKind.NativeWindows, QEMUKind.MacOS]
                                 or kvm_usable())      # kvm_usable() == access("/dev/kvm", R_OK|W_OK)
```

On Linux without usable `/dev/kvm`, the run is **full software emulation (TCG)** — roughly 10–30× slower — and it
prints no warning. Every `WebContent` process spawn, every JS parse, every frame is paid for in emulation. Opening
an app then looks like a hang, and the whole desktop feels broken.

**Check, in one line, while the VM is running:**

```sh
ps -eo args | grep -m1 '[q]emu-system' | tr ' ' '\n' | grep -A1 -E '^-accel$|^gl='
```

- `-accel kvm` → this is not the problem, go to §2.
- `-accel tcg` → this is it. Confirm the cause: `ls -l /dev/kvm` and `groups`.
  - No `/dev/kvm` at all: the host is a VM without nested virtualisation, or a cloud instance without it enabled.
    Nothing in Serenity's build fixes that; run on a host with KVM, or accept TCG and shrink the workload.
  - `/dev/kvm` exists but the user is not in the `kvm` group: `sudo usermod -aG kvm "$USER"`, log out and back in.
  - Forcing it is also a test: `SERENITY_VIRTUALIZATION_SUPPORT=1 Meta/serenity.sh run x86_64` — QEMU will fail
    loudly if KVM is genuinely unavailable.

## 2. GPU acceleration falls back to software (`gl=off`)

Same file: the display backend is `gtk,gl=on` / `sdl,gl=on` only when `virglrenderer` is installed and the host is
not Linux-with-NVIDIA; otherwise `gl=off`. With `gl=off`, the guest's rendering is software, so a CAD viewport that
repaints is expensive even under KVM.

Check the same `ps` line for `gl=on` / `gl=off`, and `ldconfig -p | grep virglrenderer` on the host.

### 2b. What "it wants no-GL" actually is

`Meta/run.py` chooses the display backend and, with it, the GPU device:

```python
elif "gtk" in qemu_display_info and has_virgl() and not is_linux_with_nvidia_graphics:
    config.display_backend = "gtk,gl=on"
elif "sdl" in qemu_display_info and has_virgl():
    config.display_backend = "sdl,gl=on"
...
else:
    config.display_backend = "gtk,gl=off"        # and sdl,gl=off / cocoa,gl=off variants
```

and the device follows the backend (`virtio-vga-gl` when GL is on, `virtio-gpu-pci` otherwise). `has_virgl()` is
just `"virglrenderer" in ldconfig -p`. So `gl=off` happens when:

- the host has **no virglrenderer** (very common on minimal hosts and CI images),
- the host is **Linux with NVIDIA** and the backend would be `gtk` (the code says `gtk,gl=on` is broken there),
- it is **multi-screen** and would use `sdl`,
- it is **QEMU on Windows** or **SerenityOS as the host**.

With `gl=off` there is no 3D-capable virtio-gpu in the guest, so `LibWeb`'s WebGL (backed by `LibGL`/`LibAccelGfx`)
has nothing to talk to. Force the backend once virglrenderer is installed:

```sh
ldconfig -p | grep virglrenderer                     # on the host: is it there at all?
SERENITY_QEMU_DISPLAY_BACKEND="sdl,gl=on" Meta/serenity.sh run x86_64
```

On a host with no GPU at all (a cloud VM), `gl=on` still ends up on llvmpipe and remains slow — and under **TCG**
(§1) no GL mode rescues the performance anyway.

**Before chasing GL, check the app actually wants it.** CadCraft's web tree has no WebGL/shader/renderer modules
(`app/` is flat JS, no `gl`-named files), which suggests a 2D-canvas/DOM renderer: a 2D CAD viewport is CPU-bound,
so if the page never creates a WebGL context, "no GL" is a red herring and §1 (TCG) explains the sluggishness on its
own. Test with a trivial WebGL page in the same shell: if *that* works, GL was never the problem.

## 3. Guest sizing

Defaults in `Meta/run.py`: `-m 2G`, `-smp 2`. Studio plus a `WebContent` process running large JS is a tight fit at
2 GB, and two vCPUs is little for an engine plus an app. Try:

```sh
SERENITY_RAM_SIZE=4G SERENITY_CPUS=4 Meta/serenity.sh run x86_64
```

(If the guest dies or misbehaves with more CPUs, step back to 2 — some kernel/QEMU combinations are pickier.)

## 4. Separate the VM from the app before blaming either

Open, in the **same shell**:

1. a trivial page (the shell pointed at a small local `.html`, or `about:blank`);
2. the Studio hub;
3. Studio in SerenityOS's own **Browser** (`file:///usr/share/cadcraft/...`).

The answers decide the fix:

| trivial page | Studio in shell | Studio in Browser | Means |
|---|---|---|---|
| fast | hangs | hangs | VM is fine — it is the app under this engine (storage, WebGL, or a bridge wait) |
| fast | hangs | works | the **shell** is at fault — most likely a `window.cadcraftDesktop` call that never answers |
| slow | slow | slow | the VM (§1–§3) |

Two app-side suspects worth knowing:

- **Bridge waits.** The desktop shell exposes `window.cadcraftDesktop` (see `desktop-shell/src-tauri/src/files.rs`);
  a web page that `await`s a shell call which a custom shell never resolves will sit there looking hung. The web
  build works in a plain browser, so it must have a fallback — but only if the fallback is reached, which a
  half-implemented bridge can prevent.
- **Storage origin.** Tauri serves the app from a fixed origin (`cadcraft://localhost`) because recovery copies live
  in browser storage. A shell loading `file://` changes those APIs; a page that awaits storage during start-up can
  stall. The Studio screenshot's empty "Recent files" is consistent with this (and with a fresh profile).

## 5. What a rebuild can and cannot fix

- Cannot: TCG, `gl=off`, RAM/CPU sizing, a shell that never answers a bridge call. All are launch-time choices.
- Can: a non-optimised build. Check what was actually compiled:

  ```sh
  grep -o -- '-O[0-3s]' Build/x86_64/build.ninja | sort | uniq -c
  ```

  If that shows `-O0`, the engine was built unoptimised and LibWeb will be slow no matter what — rebuild with the
  normal release flags. If it shows `-O2`/`-O3`, the build is not the problem and the rebuild will change nothing.

## What to send back

The `-accel` / `gl=` values from the `ps` line, whether `/dev/kvm` exists and is writable by the user, the guest's
`-m`/`-smp`, and the answers to the three-way test in §4. Those four facts pin it down; everything else is guessing.
