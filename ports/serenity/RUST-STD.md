# Rust's `std` on SerenityOS: what exists, what we do, what to do when upstream lands

Written 2026-11-10 after the port had been built on the assumption "there is no std for SerenityOS". That
assumption was wrong in a way worth writing down: **std works here today**, and the reason it works is the very
work that is *not* upstream yet.

## The facts, checked against the sources

| Question | Answer | Evidence |
|---|---|---|
| Does rustc know a SerenityOS target? | **No.** Not in stable 1.99, not in nightly. | `rustc --print target-list \| grep -i serenity` → empty |
| Is a target upstream? | In review. `{x86_64,aarch64}-unknown-serenity`, **tier 3**, opened 2026-10-17, `S-waiting-on-review`, assigned davidtwco, maintainers ADKaster + nico. | [rust-lang/rust#164483](https://github.com/rust-lang/rust/pull/164483) |
| Does `libc` have SerenityOS declarations on crates.io? | **No.** | `libc 0.2.190`'s `src/unix/` has no serenity module |
| Is a `libc` port upstream? | Draft PR, depends on the target PR. | [rust-lang/libc#5681](https://github.com/rust-lang/libc/pull/5681) |
| Did std ever work on SerenityOS? | **Yes — out of tree, in 2022**, which is how SerenityOS shipped Rust applications in its base image. The patches bitrot. | PR 164483 body |
| Is the LLVM side there? | Yes: clang driver support for the triple landed in LLVM 23. | llvm-project#187941, cited in the PR |

The PR body says it plainly:

> Previous work in 2022 allowed us to write rust applications with std support as part of the base OS image, but
> those patches have bitrotted since. This is the first step of upstreaming that work.

So the sequence is **target → libc → std**, in that order, and the first two are in review right now.

## What this port does instead

Three pieces, none of them new:

1. **A target spec of our own** — `ports/serenity/targets/x86_64-unknown-serenity.json`, whose `metadata` field
   says `"custom spec mirroring rust-lang/rust#164483"`. It sets `os: serenity`, `target-family: ["unix"]`,
   `dynamic-linking: true`, `panic-strategy: abort`, and names the linker wrapper `x86_64-serenity-gcc`
   (`ports/serenity/bin/`).
2. **`-Zbuild-std`** — `cargo +serenity-std-cadcraft build … -Zbuild-std=std,panic_abort` (this port's alias, not the
   shared `serenity-std`: see the note at the end), so `libstd` is compiled from
   source for the target and lands in `target/x86_64-unknown-serenity/debug/build/std/*/out/libstd-*.rlib`.
   std then takes its *unix* PAL, because the spec says the family is unix.
3. **A patched `libc`, twice** — the product's crates patch crates.io to `ports/serenity/vendor/libc`: the
   **published 0.2.191** with `src/unix/serenity/` added (the 2022-era declarations, adapted; the file
   `SERENITY.md` there lists the edits), so every other platform compiles what crates.io publishes. std's own build
   patches *its* `libc 1.0.0-alpha.5` to `ADKaster/rust-libc` @ `29368b4`. Different major versions for different
   consumers; both are in `provision/inputs.env`.

## How the toolchain is made, and how to make it

It is a copy of a stock nightly with **one directory patched**; nothing is rebuilt from rustc's sources:

```sh
ports/serenity/provision/toolchain/make-toolchain.sh
```

installs `nightly-2026-11-07` (its rustc is `1.101.0-nightly c980177d8`, *dated* 2026-11-06) with `rust-src`,
copies it to `~/cadcraft-port/toolchains/serenity-std`, and applies `provision/toolchain/library.patch`:

* the SerenityOS arms in `library/std` (16 existing files plus the new `library/std/src/os/serenity/`),
* the `panic_abort` / `panic_unwind` / `backtrace` `libc` bump to `1.0.0-alpha.5` and the `[patch.crates-io]` pin,
* `std/build.rs`'s `|| target_os == "serenity"`.

The `bin/rustc` in the result is **byte-identical** to the channel's; only `lib/rustlib/src/rust/library` differs.
The patch is 27 files and has been verified the other way round: applied to a fresh `nightly-2026-11-07`
`library/`, the result matches the installed toolchain exactly (the patch's one deliberate difference from the
install on this host is described in `provision/README.md`: the local `libc` path is a pinned git rev).
`ports/serenity/provision/check.sh` verifies the toolchain and every other piece the scripts assume.

`STD-ATTEMPT.md` is the *earlier attempt* (PR 165303's library hunks applied by hand in 2026-11-07); it is history.
The shipped toolchain is what `library.patch` encodes.

That is why the app can use `std::fs`, `std::rc`, `std::cell`, `std::time` and run on the target while rustc has
never heard of SerenityOS.

## The old fork, and what replaced it

Until 2026-12-07 the product pinned a fork (libc 0.2.131 of 2022, relabelled 0.2.191). The reason to hold it was that
the upstream SerenityOS work had moved to libc's **`new/` layout** (59 files under `src/new/serenity/`), while std
still depended on libc 0.2 — so "pick up the new declarations" was not a mechanical merge, and a fork was not
crates.io for anyone else.

`f0a33d07` settled it the other way: the *published* 0.2.191 with one `src/unix/serenity/mod.rs` and a few edits to
`src/unix/mod.rs`, patched in by the root `Cargo.toml` (`ports/serenity/vendor/libc/SERENITY.md` records them). It is
still the 0.2 line, it is in the tree, and nothing on any other platform changes. The `new/` layout remains the thing
to move to *with* a libc 1.0 / std bump.

## What it costs, and the one we fixed

* **The toolchain alias is shared, and it moves.** `serenity-std` is a rustup alias anyone on the machine can repoint; it
  was moved to 1.102.0-nightly on 2026-12-06 by another port, after which this port's cross build no longer compiled
  `core` (and `std` wanted `pthread_getattr_np`, which Serenity's LibC does not provide). `run-tests.sh` therefore
  resolves `serenity-std-cadcraft` (this port's 1.101.0-nightly), then `serenity-std-101`, then the shared alias, and
  `TOOLCHAIN=` overrides. Keep that in mind before blaming a build on the code.
* **A pinned, nightly toolchain.** `-Zbuild-std` is unstable; every nightly bump can move under us, and the JSON
  spec is ours to maintain.
* **crates.io compatibility.** This used to bite: while the product pinned a fork, every dependency that touches
  `libc` resolved to it, and the fork predated libc 0.2.190's generated `Default` impls (`wgpu-hal` calls
  `libc::timespec::default()`). The fork was fixed on 2026-11-10, and `f0a33d07` removed the class of problem by
  vendoring the published crate instead.
* **`std::sys` gaps that only show when a crate uses them**: threads, sockets, signals, process. The app uses
  files, `Rc`/`RefCell` and time, so it never notices — a net or thread-using dependency would.

## When upstream lands

Nothing here is urgent; the port ships without it. In order:

1. rust#164483 merges → pin a rustc that has `x86_64-unknown-serenity`; keep the JSON spec only as documentation
   of what we used to need, and drop `-Zjson-target-spec`.
2. libc#5681 merges → drop `[patch.crates-io] libc` **only if** std's libc dependency has picked it up; otherwise
   keep the fork pinned by commit (it is still the 0.2 line).
3. std for the target → drop `-Zbuild-std`, use `rustup target add`, and the nightly pin goes away with it.

Until then, the honest description of the port's toolchain is: *a custom target spec, build-std, and a 0.2-era
libc fork — the 2022 work, revived, not replaced.*
