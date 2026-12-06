#!/bin/sh
# boot.sh — run the built SerenityOS image in QEMU and take screenshots of it.
#
#   ports/serenity/boot.sh [seconds]           boot, wait, write shot.ppm + shot.png, leave QEMU running
#   ports/serenity/boot.sh --stop              stop the running instance
#
# The kernel goes in with -kernel (multiboot), the image is an NVMe drive (Serenity's own default on x86_64),
# and the display is a VNC server plus a QMP socket: no X/Wayland session needed on this host, and the screen
# can be captured with QMP's screendump at any time.
#
# Notes measured on this host:
#   * `-cpu host -enable-kvm` is required. Under TCG the userland dies with SIGILL (instructions QEMU's
#     default CPU model does not implement) and the VM takes minutes to reach the desktop.
#   * 2 GiB or more: with 1 GiB SystemServer starts failing allocations and services get killed.
set -eu
BUILD="${SERENITY_BUILD_DIR:-${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}/Build/x86_64clang}"
IMAGE="${SERENITY_DISK_IMAGE:-/media/BNG/serenity-build/disk.ext2}"
OUTDIR="${OUTDIR:-/media/BNG/serenity-build}"
QMP="$OUTDIR/qmp.sock"
WAIT="${1:-60}"

if [ "$WAIT" = "--stop" ]; then
    pkill -f "^qemu-system-x86_64 -machine q35" 2>/dev/null || true
    echo "stopped"
    exit 0
fi

[ -f "$BUILD/Kernel/Kernel" ] || { echo "boot: no kernel at $BUILD/Kernel/Kernel (run build-os.sh)"; exit 2; }
[ -f "$IMAGE" ] || { echo "boot: no image at $IMAGE (run make-image.sh)"; exit 2; }

pkill -f "^qemu-system-x86_64 -machine q35" 2>/dev/null || true
rm -f "$QMP" "$OUTDIR/serial.log"

qemu-system-x86_64 -machine q35 -enable-kvm -cpu host -m 2G -smp 2 \
    -kernel "$BUILD/Kernel/Kernel" -append "root=nvme0:1:0 serial_debug" \
    -drive file="$IMAGE",if=none,format=raw,id=boot-drive \
    -device i82801b11-bridge,id=bridge4 \
    -device nvme,serial=deadbeef,drive=boot-drive,bus=bridge4,logical_block_size=4096,physical_block_size=4096 \
    -vga std -display none -vnc 127.0.0.1:20 \
    -serial file:"$OUTDIR/serial.log" -qmp unix:"$QMP",server,nowait -no-reboot &
QEMU_PID=$!

echo "qemu pid $QEMU_PID; serial: $OUTDIR/serial.log; vnc: 127.0.0.1:20; waiting ${WAIT}s"
sleep "$WAIT"

python3 - "$QMP" "$OUTDIR/shot.ppm" <<'PY'
import json, socket, sys
qmp, out = sys.argv[1], sys.argv[2]
s = socket.socket(socket.AF_UNIX)
s.connect(qmp)
f = s.makefile("rwb")
f.readline()  # greeting

def cmd(obj):
    f.write((json.dumps(obj) + "\n").encode())
    f.flush()
    while True:
        line = f.readline().decode().strip()
        if not line:
            continue
        d = json.loads(line)
        if "return" in d or "error" in d:
            return d

cmd({"execute": "qmp_capabilities"})
print(cmd({"execute": "screendump", "arguments": {"filename": out}}))
PY
if command -v convert >/dev/null 2>&1; then
    convert "$OUTDIR/shot.ppm" "$OUTDIR/shot.png" && echo "screenshot: $OUTDIR/shot.png"
fi
echo "running; stop with: $0 --stop"
