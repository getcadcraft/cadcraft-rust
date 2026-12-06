# CadCraft on SerenityOS: installing it without a compiler

There is no installer wizard and no package manager that can install a third-party binary on SerenityOS (see
[../README.md](../README.md) for why). The release is a tarball of files the system already knows how to use, plus two
ways to put it in place; both also record the install in the OS's own ports database, so `/bin/PackageManager -l` lists
it afterwards.

## 1. Into an existing disk image, from the host (recommended)

A running SerenityOS mounts `/bin` (and the rest of the root) read-only — `/etc/fstab` says `immutable,ro` — so a
system-wide install cannot write `/bin` from inside a booted machine. Writing the image is therefore the normal way to
install a third-party app, and the reason this is the recommended path.

```sh
# download the release asset and its checksum
sha256sum -c cadcraft-serenity-<version>-x86_64-serenity.tar.gz.sha256
packaging/serenity/install-into-image.sh \
    --image ~/serenity/disk.ext2 \
    --tarball cadcraft-serenity-<version>-x86_64-serenity.tar.gz
```

`install-into-image.sh` writes the four files into the image with `debugfs` and sets owner `0:0` and the right modes:
`/bin/cadcraft-serenity`, `/res/apps/CadCraft.af`, `/res/icons/16x16/app-cadcraft.png`,
`/res/icons/32x32/app-cadcraft.png`. It also adds the one line that makes the OS's package manager list the install (see
[What the package manager knows](#what-the-package-manager-knows)). It verifies the `.sha256` when it is next to the
tarball, is safe to run again (an existing file is replaced, not duplicated), and runs `e2fsck -fn` afterwards. Boot the
image: CadCraft is under **Start > Graphics**. Nothing is compiled and no SerenityOS source tree is needed.

Uninstall by deleting the four files and the `manual CadCraft …` line from the image (or from a running system); a port
install can remove itself with `./package.sh uninstall`.

## 2. Into a SerenityOS root you can write

The same installer fills a staged tree (the tested mode), or a root you have mounted writable from another system:

```sh
tar -x -f cadcraft-serenity-<version>-x86_64-serenity.tar.gz
cd cadcraft-serenity-<version>-x86_64-serenity
./install.sh --root /some/writable/root
```

Run it as `./install.sh` (or `/bin/sh install.sh`), **not** `sh install.sh`: SerenityOS's default Shell aliases `sh` to
`Shell` (`/etc/shellrc`), and `Shell`'s default dialect has no `case`, so it rejects this script. Invoked by the name
`sh`, the same binary selects its POSIX parser, which is what the shebang does. On a *running* system the same
`./install.sh` (no `--root`, with `su`) fails at `/bin` with "Read-only filesystem" and says so, because of the mount
above.

The same `install.sh` also takes `--root <dir>`, which is how a staged tree is filled on the host. The package is
self-contained: the x86_64-serenity binary is precompiled.

## What the package manager knows

SerenityOS's package manager is `/bin/PackageManager` (the source lives in `Userland/Utilities/pkg`, and its messages
still say `pkg:`). It has three options and no install verb: `-u` downloads the port list
(`Ports/AvailablePorts.md` from upstream) into `/usr/Ports/AvailablePorts.md`, `-l` prints the manually installed ports,
and `-q <name>` looks a name up. What `-l` prints comes from `/usr/Ports/installed.db`, whose format is the port
system's:

```
manual <port> <version>
auto   <port> <version>
dependency <port> <dep> …
```

`Ports/.port_include.sh`'s `addtodb` appends the `manual` line at the end of a host-side `./package.sh` install, and that
line — not the files — is what makes a package "installed" as far as the OS is concerned. Both installers here write it
too, replacing an older `manual CadCraft` line so a reinstall or a version bump is one entry, and the port path then
finds its own `addtodb` step already satisfied. `PackageManager` opens the database for append as well as read, so a
normal user cannot even list it; it is a root tool (`su -c 'PackageManager -l'`, or `pls`).

Installed into an image with the release tarball, in the running system:

![PackageManager listing the installed CadCraft](../../ports/serenity/os-packagemanager.png)

That run also shows the other half of the truth: `PackageManager -q CadCraft` answers `No match for queried name`, because
the port list is upstream's and CadCraft is not in it. An external port is installed and listed, but not part of
upstream's catalogue until the port is submitted there.

## SerenityOS's Shell, tested

The installer is exercised under SerenityOS's own Shell, not only under the host's `/bin/sh`, because that Shell is not
bash and differs in exactly the places an installer notices. What the test found, and what the package now does:

| what | SerenityOS's Shell | the package |
|---|---|---|
| `set -eu` | `set` has no such options; prints usage, does not enable anything | no `set -e`; every step is checked explicitly |
| `${var%...}`, `${var:-...}` | only plain `$var` / `${var}` are implemented | prefixed tests (`[ "x$ROOT" != x ]`) and a `case` for `/` |
| `$(cd … && pwd)` | the `pwd` job's output is lost and "Job … exited" is printed | `HERE=$(dirname "$0")` |
| `tar -xzf FILE` | short options are not combined; "exactly one of -c, -x, and -t can be used" | `tar -x -f FILE` (the suffix selects gzip) |
| `sh install.sh` | interactively or via `-c`, `/etc/shellrc`'s `sh=Shell` alias applies and the **non-POSIX** parser reads the script, stopping at `case`; a script file skips the rc files, so it can work from inside a script and still fail for a person | documented to run `./install.sh` or `/bin/sh install.sh` |
| `[ "$EMPTY" = / ]` | an empty quoted word is dropped, so the test is malformed ("too many arguments") | `[ "x$ROOT" != x ]`-style comparisons |

The staged install under that Shell (as root, through `su`), with the mode and owner it set:

![the package installed into a staged root under SerenityOS's own Shell](../../ports/serenity/os-serenity-shell.png)

## 3. For SerenityOS port development (external port)

The release also ships `dist/Ports/CadCraft/package.sh` (and the whole `Ports/` tree as
`cadcraft-serenity-<version>-port.tar.gz`), generated with the release URL and its SHA-256. It downloads
the *prebuilt* tarball and installs it (no compilation), and it sets no `launcher_*` variables on purpose: the package's
own `CadCraft.af` is installed by `install.sh`, and a second launcher entry would put two identical "CadCraft" rows in
the Start menu.

```sh
export SERENITY_PORT_DIRS=/path/to/dist/Ports
cd Ports/CadCraft && ./package.sh
```

The port also writes the `plist` the port system's `uninstall` step reads, so `./package.sh uninstall` removes the
files and the `manual CadCraft` line again. (No port in the SerenityOS tree writes a plist, so `uninstall` cannot work
for any of them; the line is in the build directory the step runs from.) Installed through the port, the `addtodb` step
finds the line `install.sh` already wrote and reports "already installed" rather than adding a second one, so the
database ends with exactly one entry.

## Building the release artifact (maintainers)

```sh
VERSION=0.12.1-rust.1 packaging/serenity/package.sh
```

It packages `target/x86_64-unknown-serenity/debug/cadcraft-serenity` (building it with
[`ports/serenity/build-gui.sh`](../../ports/serenity/build-gui.sh) if it is absent), then runs
`packaging/serenity/selftest.sh` on the artifact it just made - both installers, twice each, against a fake ext2 image,
checking the files, the ownership and the one `manual CadCraft` database line - and writes
`dist/cadcraft-serenity-<version>-x86_64-serenity.tar.gz` and its `.sha256`, and generates the external port. The
tarball's layout is

```
cadcraft-serenity-<version>-x86_64-serenity/
    bin/cadcraft-serenity          mode 755, prebuilt for x86_64-serenity
    res/apps/CadCraft.af           Start menu entry (Category=Gra&phics, the tree's spelling)
    res/icons/{16x16,32x32}/app-cadcraft.png
    share/doc/cadcraft/{README.md,LICENSE,NOTICE,VERSION}
    install.sh
```

`ports/serenity/make-image.sh` installs the launcher, the icons and the port database line only when the image also has
the binary, so a stock image stays stock and an image built with the app gets one working menu entry and one
`manual CadCraft <version>` row in `/usr/Ports/installed.db`.

The SerenityOS artifact is verified end to end on this machine: the tarball is installed into an image with no CadCraft,
the image boots, and Start > Graphics > CadCraft opens it (`../../ports/serenity/os-installed.png`).
