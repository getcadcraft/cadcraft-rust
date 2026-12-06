# Precompiled CadCraft

This directory builds the artifacts people **install**; nobody installs by compiling. The repository is still built
from source by developers (`cargo xtask ci`, `ports/serenity/build-gui.sh`), but a release is a set of files a person
downloads and runs.

## What each platform gets

| platform | artifact | install |
|---|---|---|
| Linux | `cadcraft-<version>-linux-<arch>.tar.gz` (binary, `.desktop`, 256 px icon, docs, `install.sh`) | `tar xzf … && cd … && sh install.sh --user` (or `sudo sh install.sh` for `/usr/local`) |
| Windows | `cadcraft-<version>-windows-x86_64.zip`; `cadcraft-<version>-windows-setup.exe` when Inno Setup is present | unzip and run `cadcraft.exe`, or run the setup wizard |
| macOS | `cadcraft-<version>-macos-<arch>.zip` and `.dmg` (`CadCraft.app` with the code-drawn `.icns`) | open the `.dmg`, drag `CadCraft.app` to Applications |
| SerenityOS | `cadcraft-serenity-<version>-x86_64-serenity.tar.gz` (prebuilt target binary, launcher, icons, docs, `install.sh`) + `.sha256`; an external `Ports/CadCraft` | `packaging/serenity/install-into-image.sh` (host, no Serenity tree; the normal path, since a booted Serenity mounts `/bin` read-only), or `./install.sh` into a writable root, or the external port |

All four artifacts are built from the same commit, and all four icons are drawn by the same code
(`cc-serenity-gui::appicon`, `--write-icons`): PNGs, a Windows `.ico` and a macOS `.icns`.

## SerenityOS: why this and not an installer wizard

SerenityOS has no installer framework for third-party applications, and its users do not compile at install time:

- **Applications live in the image.** `/bin` and `/res` are part of the system; the Start menu is built from
  `/res/apps/*.af` at boot. The OS has no `apt`/`.msi`/`.dmg` equivalent for app binaries.
- **`Ports/` is a developer build system.** A `Ports/*/package.sh` runs on the Host build machine, with the SerenityOS
  cross toolchain and sysroot, and installs into `Build/<arch>/Root`. It can also download a *prebuilt* tarball and
  install it (this repository's port does exactly that), but it is not a user-facing package manager.
- **The package manager only reports.** `/bin/PackageManager` (built from `Userland/Utilities/pkg`; its messages still
  say `pkg:`) compares the upstream port list with `/usr/Ports/installed.db` and says what is installed and whether a
  newer version exists. It has no install verb. The database line is the install record, though, so both installers
  here write it — the same `manual CadCraft <version>` line a host-side port install adds — and `PackageManager -l`
  then lists the package.

So the install path that matches the OS is a **prebuilt package plus a writer for the image**: the release tarball, a
host-side tool that writes it into an ext2 image with `debugfs` (no Serenity checkout, no compiler, no rebuild), and the
same package's `install.sh` for a running system as root. For developers the release also generates an external
Serenity port (`SERENITY_PORT_DIRS=<dist>/Ports`) that downloads the release asset and installs it, with no build step.
A "wizard" would be a new GUI application with no OS integration to hook into; the two commands above are shorter and
auditable.

`ports/serenity/make-image.sh` bakes the app into the image it builds *when the binary is present* (the screenshot and
port-development path), with the same launcher, icons and port-database line the installer writes; a plain image has no
CadCraft, and the installer adds it. The installed app, launched from the
Start menu after installing into an otherwise stock image:

![CadCraft launched from the Start menu after installing the release tarball into an image](../ports/serenity/os-installed.png)

## Publishing a release

The workflow in `.github/workflows/release.yml` builds and publishes on a `v*` tag (a manual dispatch only builds):

```sh
git tag v0.12.1-rust.1 && git push origin v0.12.1-rust.1
```

It builds Linux (x86_64), macOS (x86_64 and arm64) and Windows artifacts and attaches them to the GitHub Release. The
SerenityOS asset needs a machine with the SerenityOS sysroot and the toolchain in `ports/serenity/RUST-STD.md`; set the
repository variable `SERENITY_RUNNER=true` once such a self-hosted runner is registered, and it uploads the tarball to
the same release. Without it, the other three assets are released and the Serenity artifact can be built and uploaded
by hand:

```sh
VERSION=0.12.1-rust.1 packaging/serenity/package.sh
gh release upload v0.12.1-rust.1 dist/cadcraft-serenity-0.12.1-rust.1-x86_64-serenity.tar.gz \
    dist/cadcraft-serenity-0.12.1-rust.1-x86_64-serenity.tar.gz.sha256
```

Publishing and the domain are the owner's decisions (the project rules put releases and deployments there); the
workflow is the tool, the tag is the decision.

## What is verified where

- **SerenityOS**: built and verified end to end on this machine - the tarball is installed into an image that has no
  CadCraft, the image boots, and the Start menu launches the installed app (the screenshot above). The package contents,
  the launcher entry, the file modes and the image check are all exercised. The in-system installer is also run under
  SerenityOS's own Shell against a staged root (see [serenity/README.md](serenity/README.md)): that Shell has no
  `set -e`, no `${var%...}`, no combined `tar` flags and an `sh` alias, so the script avoids all four and the docs use
  `./install.sh`.
- **Linux**: the packager builds the release binary and the tarball on this machine; install scripts are POSIX `sh`
  and have no platform-specific steps beyond the icon cache refresh.
- **Windows and macOS**: the scripts are for those systems and are exercised by the release workflow, not on this Linux
  host: the macOS bundle is `CadCraft.app` + `.icns` + `Info.plist` + `hdiutil`, and the Windows artifact is a portable
  zip plus an Inno Setup script. Signing and notarisation are opt-in (`CODESIGN_IDENTITY`, `NOTARY_PROFILE`) because
  they need the owner's certificates.
