#!/usr/bin/env bash
# Verify the SerenityOS port end to end.
#
#   ports/serenity/verify.sh            # everything that can run here
#   SERENITY_SRC=... ports/serenity/verify.sh
#
# Three independent checks, each of which fails on its own:
#   1. the libc bindings match SerenityOS's headers (C vs Rust, sizeof/offsetof/constants)
#   2. every engine crate builds for x86_64-unknown-serenity in the shipped configuration (`std`)
#   3. the window binary builds, and the host test suites still pass (the port must not regress the product)
#
# The behavioural gate is elsewhere and is the one that matters: `ports/serenity/run-tests.sh` builds both
# suites for the target and runs them inside SerenityOS, and `ports/serenity/e2e.py` boots a packaged image
# and screenshots the window.
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
cd "$repo"

fail=0
say() { printf '\n== %s ==\n' "$1"; }
# the logs are written under reports/, which is gitignored (it is scratch, not a deliverable)
mkdir -p "$here/reports"

# The engine crates the port builds for the target (each `build.sh check -p` proves one).
target_crates=(cc-geom cc-lang cc-drawing cc-cad cc-cad-geom cc-m3d cc-manifold cc-part cc-takeoff cc-gcons
               cc-io-dwg cc-io-m3d cc-platform)
# The host suites the port must not regress.
host_crates=(cc-geom cc-lang cc-drawing cc-cad cc-m3d cc-manifold cc-cad-geom cc-part cc-takeoff cc-gcons
             cc-io-dwg cc-io-m3d cc-platform)

say "1/3 ABI check against SerenityOS headers"
if [ -n "${SERENITY_SRC:-}" ]; then
    if SERENITY_SRC="$SERENITY_SRC" "$here/abi-check/compare.sh" | tail -1; then :; else fail=1; fi
else
    echo "skipped (set SERENITY_SRC=/path/to/serenity to run it)"
fi

say "2/3 target build: ${target_crates[*]}"
for c in "${target_crates[@]}"; do
    printf '%-16s ' "$c"
    if "$here/build.sh" check -p "$c" >"$here/reports/target-$c.log" 2>&1; then
        echo OK
    else
        echo FAIL
        grep -m5 '^error' "$here/reports/target-$c.log" || true
        fail=1
    fi
done

say "3/3 the shipped build and the host suites"
printf 'window binary    '
if "$here/build-gui.sh" >"$here/reports/build-gui.log" 2>&1; then
    tail -1 "$here/reports/build-gui.log"
else
    echo FAIL
    tail -5 "$here/reports/build-gui.log"
    fail=1
fi
if cargo test -j 4 "${host_crates[@]/#/-p}" >"$here/reports/host-test.log" 2>&1; then
    grep -E '^test result' "$here/reports/host-test.log" | awk -F'[ ;]' '{p+=$4; f+=$6} END {printf "host: %d passed, %d failed\n", p, f}'
else
    echo "host tests FAILED (see $here/reports/host-test.log)"
    fail=1
fi

if [ "$fail" -ne 0 ]; then
    echo
    echo "PORT CHECK FAILED"
    exit 1
fi
echo
echo "PORT CHECK OK"
