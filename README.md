# CadCraft in Rust (test version)

> **This repository has moved.** The code, with its whole history (the same commits and authors), continues in
> **[getcadcraft/ports](https://github.com/getcadcraft/ports)**, under `serenity/`: CadCraft Studio in `studio/`, the
> eight apps in `apps/`, shared code in `lib/`. This repository is archived and kept as it was on 2026-12-11, with its
> pull requests and branches. New work, issues and pull requests go to `getcadcraft/ports`.

A test version of [CadCraft](https://getcadcraft.com) written in Rust: the same apps, files and help as the
JavaScript CadCraft 0.5, rebuilt on one Rust codebase for the desktop and the browser (WebAssembly + WebGPU).
It is a test version; CadCraft itself is the JavaScript build.

Preview: https://rust.getcadcraft.com (unlisted).

Status: see [ROADMAP.md](ROADMAP.md) and [docs/roadmap.md](docs/roadmap.md).

## Install

Precompiled builds, so using CadCraft needs no toolchain: [packaging/README.md](packaging/README.md).

- **Linux**: `cadcraft-<version>-linux-<arch>.tar.gz` - extract and run `sh install.sh --user` (or with `sudo` for
  `/usr/local`).
- **Windows**: portable zip, or the setup wizard when the release has one.
- **macOS**: `CadCraft.app` in a `.dmg`.
- **SerenityOS**: a prebuilt x86_64-serenity tarball. Install it into a disk image from any host with
  `packaging/serenity/install-into-image.sh` (no SerenityOS source tree, no compiler, no rebuild), or as root inside
  Serenity with the package's `install.sh`; the Start menu entry appears under Graphics, and both write the
  `/usr/Ports/installed.db` line that `PackageManager -l` lists.

Releases are built by `.github/workflows/release.yml` on a `v*` tag; the browser build is the preview above.

## Build

```sh
cargo xtask ci                 # the quality gate
cargo run -p cadcraft-cli -- info drawing.dwg
```

The toolchain is pinned in `rust-toolchain.toml`. Agents: read [AGENTS.md](AGENTS.md).

## Licence

Apache-2.0. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [THIRD_PARTY.md](THIRD_PARTY.md).
