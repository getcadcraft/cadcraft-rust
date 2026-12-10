# What the port needs on a machine, and what creates it

Every script in `ports/serenity` assumes an environment the PR does **not** ship: a patched Rust
toolchain, a SerenityOS tree built with a hand-made clang, and five C++ artefacts. This directory is
that environment, as scripts and pins rather than prose.

```sh
ports/serenity/provision/check.sh        # what is present, and the fix for each gap
```

## The pieces

| Piece | Lands at | Created by | Pinned to |
|---|---|---|---|
| Rust toolchain | `~/.rustup` alias `serenity-std-cadcraft` → `~/cadcraft-port/toolchains/serenity-std` | `provision/toolchain/make-toolchain.sh` | `nightly-2026-11-07` + `toolchain/library.patch` |
| std's `libc` | fetched by cargo | that patch | `ADKaster/rust-libc` @ `29368b4` |
| SerenityOS tree | `$SERENITY_ROOT` | you (clone + checkout) | `e70c5343` — accept with `git apply --check painter-rotated-text.patch` |
| host clang | `Toolchain/Local/clang` | `provision/serenity-host.sh` | LLVM `21.1.8` (Ubuntu) |
| OS source edits | the tree | `patch-serenity.sh` | six edits, incl. `painter-rotated-text.patch` |
| libc++ headers | `$WORK/libcxx-headers/v1` | `provision/cxx/make-libcxx-headers.sh` | LLVM 21.1.8 + `cxx/__config.patch` |
| jakt | `Toolchain/Local/jakt` | `provision/make-jakt.sh` (the tree's own `Toolchain/BuildJakt.sh`); `build-os.sh` runs it when missing and refuses to continue if the cache says jakt is off | the commit `BuildJakt.sh` pins (`14c980b0`) |
| compiler-rt builtins | `$WORK/cadcraft-rt/libclang_rt.builtins.a` | `provision/cxx/make-cxx-runtime.sh` | `compiler-rt` from `llvmorg-21.1.8` |
| libc++abi | `$WORK/llvm-src/build-libcxxabi/lib/libc++abi.a` | same | same |
| unwinder stubs | `$WORK/serenity-stubs/unwind.o` | same (compiles `link/unwind.c`) | this repo |
| rustc's linker driver | `$WORK/bin/x86_64-serenity-gcc` | same (copies `link/`) | this repo |
| kernel | `Build/x86_64clang/Kernel/Kernel` | `build-os.sh kernel` | the checkout |
| boot image | `$WORK/disk*.ext2` | `make-image.sh`, `run-tests.sh` | — |

`$WORK` defaults to `~/cadcraft-port`; `SERENITY_ROOT` to `~/cadcraft-port/serenity`. Every pin is in
[`inputs.env`](inputs.env).

## Order

```sh
git clone https://github.com/SerenityOS/serenity "$SERENITY_ROOT"
git -C "$SERENITY_ROOT" checkout e70c5343          # see inputs.env; the patch check confirms it

ports/serenity/provision/toolchain/make-toolchain.sh
ports/serenity/provision/cxx/make-libcxx-headers.sh # patched headers: every C++ compile points here
ports/serenity/provision/serenity-host.sh           # clang symlinks + the two drivers (they use them)
ports/serenity/patch-serenity.sh                    # six source edits, idempotent
ports/serenity/provision/make-jakt.sh               # distribution userland; build-os refuses without it
ports/serenity/build-os.sh                          # sysroot, libcxxrt, kernel, userland, image
ports/serenity/provision/cxx/make-cxx-runtime.sh    # builtins, libc++abi, stubs, linker wrapper
ports/serenity/provision/check.sh                   # everything above, verified
```

Order matters in two places. The patched headers must exist before anything compiles C++: the OS build's
`-isystem`, the two driver wrappers and jakt's C++ interop probe all point at them, and the *system* libc++
headers have no SerenityOS thread API ("No thread API" from `__config`). And compiler-rt builtins are
compiled against the sysroot, so `make-cxx-runtime.sh` runs after `build-os.sh` has created it; the linker
wrapper it installs is what rustc then uses. `make-cxx-runtime.sh` re-runs the headers step itself, so
running it on its own is safe.

## Third-party steps this directory does not script

* **The SerenityOS source tree** — a checkout at the pinned commit (above). This host's copy has no git
  objects (an extracted tree), so the commit is *recorded*, not re-derived; the patch's context is the
  acceptance test.
* **`llvm-project` at `llvmorg-21.1.8`** — 2.0 GB, used for `compiler-rt` and the `runtimes`
  umbrella. `git clone --depth 1 --branch llvmorg-21.1.8 https://github.com/llvm/llvm-project`
  into `$WORK/llvm-src/llvm-project-llvmorg-21.1.8`.
* **Jakt is not optional.** `provision/make-jakt.sh` runs the tree's `Toolchain/BuildJakt.sh` (which pins the
  Jakt commit); `build-os.sh` refuses to continue if `ENABLE_JAKT` ends up off, because `jakt.cmake` disables
  it silently and the image would lack the Jakt-written userland (Weather, hello-world).
* **Unicode data** — the OS build downloads UCD/CLDR/emoji/IDNA from unicode.org itself
  (`Meta/CMake/{unicode,cldr}_data.cmake`); on an offline machine, pre-place the archives under
  `Build/caches/{UCD,CLDR}` or configure `-DENABLE_UNICODE_DATABASE_DOWNLOAD=OFF`.

## The two `libc`s

std's own build pins `libc 1.0.0-alpha.5`, and `toolchain/library.patch` redirects crates.io to
`ADKaster/rust-libc` at `29368b4` (the tree the local install used, made public). That one is fetched, and it is
the toolchain's alone.

The product's crates use `libc 0.2`, and since `f0a33d07` (2026-12-07) it is **in the tree**:
`ports/serenity/vendor/libc` is the published 0.2.191 with `src/unix/serenity/` added and three small edits
(`SERENITY.md` there), patched in by the root `Cargo.toml`. There is no remote fork to fetch any more, and every
other platform compiles exactly what crates.io publishes.

The toolchain on this host was built with a **local directory** for the std one
(`libc = { path = "…/libc-main" }`). `toolchain/library.patch` as shipped differs from that install in exactly
that line — the path became the git rev above, and nothing else changed. The patch was verified by applying it to a
stock `nightly-2026-11-07` `library/` and diffing against the installed one: the only remaining difference is that
line.
