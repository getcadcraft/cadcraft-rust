#!/bin/sh
# Shared helpers for CadCraft's release scripts. Sourced by packaging/<platform>/package.sh; not run directly.
#
# The version is the release tag when the release workflow sets VERSION (e.g. VERSION=0.8.2-rust.1), otherwise
# `git describe`, otherwise the workspace version. No script invents a version the repository cannot name.
#
# Every artifact is named the same way: <product>-<version>-<os>-<arch>[.tar.gz|.zip]. The Serenity package adds
# "serenity" to the product name (cadcraft-serenity-...) because it is a different binary from the desktop app.

ROOT=$(cd "$(dirname "$0")/../.." && pwd)

die() { printf 'package: %s\n' "$*" >&2; exit 1; }
say() { printf '%s\n' "$*"; }

pkg_version() {
    if [ -n "${VERSION:-}" ]; then printf '%s\n' "${VERSION#v}"; return 0; fi
    v=$(git -C "$ROOT" describe --tags --always --dirty 2>/dev/null || true)
    [ -n "$v" ] || v=0.0.0
    printf '%s\n' "${v#v}"
}

# The directory artifacts land in: dist/ at the repository root unless DIST says otherwise.
pkg_dist() {
    d=${DIST:-$ROOT/dist}
    mkdir -p "$d"
    printf '%s\n' "$d"
}

# The release tag for a version: tags are v<version>.
pkg_tag() { printf 'v%s\n' "$1"; }

# The GitHub repository the release assets are published to.
pkg_repo() { printf '%s\n' 'getcadcraft/cadcraft-rust'; }

# The URL of an artifact's release asset, for scripts and the port template.
pkg_url() {
    printf 'https://github.com/%s/releases/download/%s/%s\n' "$(pkg_repo)" "$(pkg_tag "$1")" "$2"
}

# Copy one file into a staged tree, creating its directory and setting its mode.
stage_file() {
    src=$1 dst=$2 mode=${3:-644}
    mkdir -p "$(dirname "$dst")"
    cp "$src" "$dst"
    chmod "$mode" "$dst"
}
