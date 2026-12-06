#!/bin/sh
# run-tests.sh - build CadCraft's Rust test suites for x86_64-unknown-serenity, run them inside SerenityOS, and report.
#
#   ports/serenity/run-tests.sh                 build both suites (if needed), then boot and run them
#   ports/serenity/run-tests.sh --no-build      use the test binaries from the last build
#   ports/serenity/run-tests.sh --gui-only      only the window/raster suite (cc-serenity-gui)
#   ports/serenity/run-tests.sh --app-only      only the app suite (cadcraft-serenity)
#   ports/serenity/run-tests.sh --keep          leave QEMU running (prints the serial log and QMP socket)
#
# What it does, and why each step is there:
#
#  * `cargo +serenity-std test --no-run` builds the *same* test harness the host runs, for this target. `-Zbuild-std`
#    includes the `test` crate; nothing in the suites is host-only any more (SER157 embedded the fixtures).
#  * `-C debug-assertions=no` (CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=false) is not an optimisation: SerenityOS's libc caps
#    a thread name at 64 bytes, std's `set_name` only truncates on Linux, and libtest names each test thread after the
#    test - a name longer than 64 bytes makes std's debug assertion abort the harness. With assertions off the failed
#    name is ignored, as a release Linux build would.
#  * The suites run one per process. The target is `panic = abort`, so the first failing assertion kills the harness;
#    a failure therefore ends a suite, and its last line says where.
#  * `e2e.py` boots the image with the kernel, types the runner into the session's terminal and screenshots the result;
#    the logs land on the image's disk, which the host reads back with debugfs (no network, no clipboard).
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SERENITY="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}"
KERNEL="${SERENITY_KERNEL:-$SERENITY/Build/x86_64clang/Kernel/Kernel}"
TARGET="$ROOT/ports/serenity/targets/x86_64-unknown-serenity.json"

# This port is built and tested with rustc 1.101.0-nightly (the `serenity-std` install at 2026-11-06). The shared
# `serenity-std` alias belongs to the machine and another Serenity port moved it to 1.102 on 2026-12-06, after which the
# cross build no longer compiles `core`; so the port uses its own alias when it exists (`serenity-std-cadcraft`, or
# `serenity-std-101`) and falls back to the shared one otherwise. `TOOLCHAIN=` overrides all of this.
DEFAULT_TOOLCHAIN=serenity-std-cadcraft
[ -d "$HOME/.rustup/toolchains/$DEFAULT_TOOLCHAIN" ] || DEFAULT_TOOLCHAIN=serenity-std-101
[ -d "$HOME/.rustup/toolchains/$DEFAULT_TOOLCHAIN" ] || DEFAULT_TOOLCHAIN=serenity-std
OUT="${OUT:-$HOME/cadcraft-port/serenity-build}"
BUILD=1
WANT_GUI=1
WANT_APP=1
KEEP=
for arg in "$@"; do
    case "$arg" in
        --no-build) BUILD=0 ;;
        --gui-only) WANT_APP=0 ;;
        --app-only) WANT_GUI=0 ;;
        --keep) KEEP=--keep ;;
        -h|--help) sed -n '2,28p' "$0"; exit 0 ;;
        *) echo "run-tests: unknown argument '$arg'" >&2; exit 2 ;;
    esac
done
[ -x "$KERNEL" ] || { echo "run-tests: no kernel at $KERNEL (set SERENITY_KERNEL)" >&2; exit 2; }
mkdir -p "$OUT"

if [ "$BUILD" = 1 ]; then
    echo "run-tests: building the suites for x86_64-unknown-serenity"
    # the linker wrapper the target spec names (ports/serenity/bin), as build-gui.sh does
    PATH="$HOME/cadcraft-port/bin:$HOME/.local/bin:$PATH" \
    RUST_MIN_STACK=${RUST_MIN_STACK:-268435456} CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=false \
    cargo +${TOOLCHAIN:-$DEFAULT_TOOLCHAIN} test --target "$TARGET" -Zjson-target-spec \
        -Zbuild-std=std,panic_abort,test -Zbuild-std-features=compiler-builtins-mem -j2 \
        -p cc-serenity-gui -p cadcraft-serenity --no-run
fi

# The harness binaries land under the crates' build-script output dirs (the linker wrapper is a build script step here);
# take the newest of each.
newest() {
    # newest regular executable matching the (unquoted) glob: the harness binary, not its .d or .rlib
    for f in $(ls -t $1 2>/dev/null); do
        if [ -f "$f" ] && [ -x "$f" ]; then
            echo "$f"
            return
        fi
    done
}
GUI_BIN=$(newest "$ROOT/target/x86_64-unknown-serenity/debug/build/cc-serenity-gui/*/out/cc_serenity_gui-*")
APP_BIN=$(newest "$ROOT/target/x86_64-unknown-serenity/debug/build/cadcraft-serenity/*/out/cadcraft_serenity-*")
[ "$WANT_GUI" = 1 ] && { [ -n "${GUI_BIN:-}" ] && [ -x "$GUI_BIN" ] || { echo "run-tests: no cc-serenity-gui test binary (run without --no-build)" >&2; exit 2; }; }
[ "$WANT_APP" = 1 ] && { [ -n "${APP_BIN:-}" ] && [ -x "$APP_BIN" ] || { echo "run-tests: no cadcraft-serenity test binary (run without --no-build)" >&2; exit 2; }; }

RUN="$OUT/run-tests-root"
rm -rf "$RUN"
mkdir -p "$RUN/home/anon/tests"
[ "$WANT_GUI" = 1 ] && cp "$GUI_BIN" "$RUN/home/anon/tests/gui-tests" && chmod 755 "$RUN/home/anon/tests/gui-tests"
[ "$WANT_APP" = 1 ] && cp "$APP_BIN" "$RUN/home/anon/tests/app-tests" && chmod 755 "$RUN/home/anon/tests/app-tests"
cat > "$RUN/home/anon/runtests.sh" <<'SH'
#!/bin/sh
# Written by ports/serenity/run-tests.sh: run each suite, keep the log on the disk, and say where it stopped.
cd /home/anon || exit 1
for suite in gui app; do
    [ -x "./tests/$suite-tests" ] || continue
    echo "== $suite =="
    # --nocapture: libtest captures the test's stdout/stderr and prints them only on a normal failure; under
    # panic=abort nothing is printed, so the message would be lost and the log would end at the test's name.
    "./tests/$suite-tests" --test-threads=1 --nocapture > "$suite.log" 2>&1
    echo "$suite exit=$?"
    tail -n 2 "$suite.log"
    sync
done
echo "== done =="
SH
chmod 755 "$RUN/home/anon/runtests.sh"

IMAGE="$OUT/disk-tests.ext2"
echo "run-tests: building a 2 GB image with the suites"
IMAGE_SIZE=2000M IMAGE_EXTRA="$RUN" "$ROOT/ports/serenity/make-image.sh" "$IMAGE" >/dev/null

SHOT="$ROOT/ports/serenity/os-tests.png"
echo "run-tests: booting SerenityOS and running the suites (about four minutes)"
# shellcheck disable=SC2086
python3 "$ROOT/ports/serenity/e2e.py" --disk "$IMAGE" --kernel "$KERNEL" \
    --command /home/anon/runtests.sh --settle 240 --no-canvas-check --serial "$OUT/serial-tests.log" \
    --shot "$OUT/os-tests-raw.png" $KEEP >/dev/null || true

status=0
for suite in gui app; do
    log=$(debugfs -R "cat /home/anon/$suite.log" "$IMAGE" 2>/dev/null | tr -d '\000')
    [ -n "$log" ] || continue
    last=$(printf '%s\n' "$log" | grep -E '^test result:' | tail -1)
    if [ -z "$last" ]; then
        last=$(printf '%s\n' "$log" | grep -v '^$' | tail -1)
        status=1
    fi
    printf '%-22s %s\n' "$suite:" "$last"
done
echo "run-tests: logs in $IMAGE (/home/anon/{gui,app}.log); screenshot $OUT/os-tests-raw.png"
[ -f "$OUT/os-tests-raw.png" ] && cp "$OUT/os-tests-raw.png" "$SHOT" 2>/dev/null || true
exit $status
