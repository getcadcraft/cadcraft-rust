#!/bin/sh
# bench.sh — the numbers the port quotes, reproducible on any host.
#
#   ports/serenity/bench.sh [segments]
#
# Builds a synthetic DXF with `segments` full-screen-crossing lines (default 100 000) and times the release binary
# on it, then times it on the sample plan. Frame time is what a viewer lives on, so the raster is measured
# separately from loading (`--timing` prints both).
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
N="${1:-100000}"
WORK="${TMPDIR:-/tmp}/cadcraft-bench"
mkdir -p "$WORK"

echo "building the release binary…"
cargo build -q --release -p cadcraft-serenity --manifest-path "$ROOT/Cargo.toml"

python3 - "$N" "$WORK/stress.dxf" <<'PY'
import random, sys
n = int(sys.argv[1])
random.seed(7)
out = []
def code(c, v):
    out.append(str(c)); out.append(str(v))
code(0, "SECTION"); code(2, "HEADER"); code(9, "$ACADVER"); code(1, "AC1015"); code(0, "ENDSEC")
code(0, "SECTION"); code(2, "TABLES"); code(0, "TABLE"); code(2, "LAYER"); code(70, 1)
code(0, "LAYER"); code(2, "0"); code(70, 0); code(62, 7); code(6, "CONTINUOUS"); code(0, "ENDTAB"); code(0, "ENDSEC")
code(0, "SECTION"); code(2, "ENTITIES")
for _ in range(n):
    code(0, "LINE"); code(8, "0")
    code(10, f"{random.uniform(0, 5000):.2f}"); code(20, f"{random.uniform(0, 5000):.2f}")
    code(11, f"{random.uniform(0, 5000):.2f}"); code(21, f"{random.uniform(0, 5000):.2f}")
code(0, "ENDSEC"); code(0, "EOF")
open(sys.argv[2], "w").write("\n".join(out) + "\n")
PY

BIN="$ROOT/target/release/cadcraft-serenity"
echo
echo "== $N segments (full-screen lines) =="
"$BIN" "$WORK/stress.dxf" --shot "$WORK/stress.ppm" --size 1200x800 --timing 2>&1 | grep timing

echo
echo "== sample plan (535 segments) =="
"$BIN" "$ROOT/apps/cadcraft-serenity/sample/plan.dxf" --shot "$WORK/plan.ppm" --size 1200x800 --timing 2>&1 | grep timing

echo
echo "== kitchen-equipment.dwg (174 KB, real file) =="
"$BIN" "$ROOT/assets/samples/kitchen-equipment.dwg" --shot "$WORK/kitchen.ppm" --size 1200x800 --timing 2>&1 | grep timing
