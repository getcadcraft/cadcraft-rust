# libc for the SerenityOS port

This directory is the published `libc` 0.2.191 from crates.io with SerenityOS added. It is patched in for the
whole workspace (`[patch.crates-io]` in the root `Cargo.toml`), so every other platform compiles the code it would
get from crates.io; what is added only exists under `target_os = "serenity"`.

Changes against the published crate:

| File | Change |
|---|---|
| `src/unix/serenity/mod.rs` | new: SerenityOS's types, constants and prototypes. The declarations are the SerenityOS authors' libc work of 2022 (Kling, Bertalan, Kaster) as the port carried it in a fork based on libc 0.2.131, adapted to this libc version: crate-relative paths, the shared prelude instead of local C type aliases, the current `f!` macro spelling, no hand-written `Debug` |
| `src/unix/mod.rs` | two `cfg(target_os = "serenity")` branches: the module, and the link line (`libc` only) |
| `src/new/mod.rs` | `pub use unistd::*` is not applied on SerenityOS (it has no module in the new layout) |
| `Cargo.toml` | `[lints.rust.unexpected_cfgs]` added with `cfg(target_os, values("serenity"))`: a host toolchain does not know the value and warned about each use |
| `.cargo-ok`, `.cargo_vcs_info.json` | removed (registry bookkeeping) |

Why not the fork: it was libc 0.2.131 of 2022 relabelled 0.2.191, and through the workspace patch it replaced the
libc of the Linux, macOS, Windows and web builds as well.

To move to a newer libc: copy the new published crate here, re-apply the edits above (three source files and the manifest's check-cfg entry), keep `src/unix/serenity/`.
