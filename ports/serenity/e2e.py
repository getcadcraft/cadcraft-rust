#!/usr/bin/env python3
"""e2e.py — boot the image, open a drawing in the window, and check the pixels came out.

Everything the port claims about running is checked here instead of by eye: start QEMU with the built kernel and
disk, wait for WindowServer, type a command into the session's terminal over QMP (`sendkey`, because the guest is
a real desktop), take a QMP screenshot, and assert the CadCraft window actually painted the drawing.

    ports/serenity/e2e.py --disk /path/disk.ext2 --kernel /path/Kernel [--drawing /home/anon/plan.dxf]
                          [--shot out.png] [--keep]

Exit code 0 = the window opened and painted; 1 = it did not (with the serial log path printed).

Why the terminal and not the `[CadCraft]` service entry: a SystemServer service spawned with `User=anon` gets no
supplementary groups, so it cannot connect to WindowServer (`EACCES`); a session launch can. See OS-BUILD.md.
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time

import struct


def qmp_connect(path, timeout=20.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            s.connect(path)
            f = s.makefile("rwb")
            f.readline()  # greeting
            return s, f
        except OSError:
            time.sleep(0.2)
    raise SystemExit(f"e2e: QMP socket {path} never appeared")


def qmp_cmd(f, obj):
    f.write((json.dumps(obj) + "\n").encode())
    f.flush()
    while True:
        line = f.readline()
        if not line:
            raise SystemExit("e2e: QMP closed")
        d = json.loads(line.decode().strip())
        if "return" in d or "error" in d:
            return d


def hmp(f, command):
    return qmp_cmd(f, {"execute": "human-monitor-command", "arguments": {"command-line": command}})


KEYS = {" ": "spc", "/": "slash", "-": "minus", ".": "dot", ",": "comma", ":": "shift-semicolon", "=": "equal"}


def type_text(f, text, pause=0.02):
    for ch in text:
        hmp(f, "sendkey " + KEYS.get(ch, ch))
        time.sleep(pause)
    hmp(f, "sendkey ret")


def abs_click(f, px, py, width=1024, height=768):
    """A click at a screen pixel through the guest's absolute pointer (the vmmouse), the same path qmp_type.py uses:
    `sendkey` cannot press a mouse button, and a relative `mouse_move` depends on where the pointer already was."""
    ax = int(px * 0x7FFF / max(width - 1, 1))
    ay = int(py * 0x7FFF / max(height - 1, 1))
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [
        {"type": "abs", "data": {"axis": "x", "value": ax}},
        {"type": "abs", "data": {"axis": "y", "value": ay}},
    ]}})
    time.sleep(0.12)
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [{"type": "btn", "data": {"down": True, "button": "left"}}]}})
    time.sleep(0.08)
    qmp_cmd(f, {"execute": "input-send-event", "arguments": {"events": [{"type": "btn", "data": {"down": False, "button": "left"}}]}})


def screenshot(f, path):
    qmp_cmd(f, {"execute": "screendump", "arguments": {"filename": path}})


CANVAS = (30, 30, 30)  # the raster's canvas colour (0xFF1E1E1E); nothing else on this desktop uses it


def ppm_stats(path):
    """(width, height, canvas pixels, fraction that is not the bare desktop).

    The canvas colour is the telling one: the desktop is grey (80,80,80) and the terminal black (0,0,0), so pixels
    of (30,30,30) are CadCraft's drawing surface and nothing else. Counting them is what separates "a window is
    open" from "the app actually painted the drawing".
    """
    with open(path, "rb") as fh:
        data = fh.read()
    if not data.startswith(b"P6"):
        raise SystemExit(f"e2e: {path} is not a P6 PPM")
    # header: P6\n<w> <h>\n255\n
    parts, idx = [], 2
    while len(parts) < 3:
        while data[idx : idx + 1].isspace():
            idx += 1
        start = idx
        while not data[idx : idx + 1].isspace():
            idx += 1
        parts.append(int(data[start:idx]))
    idx += 1
    w, h, _ = parts
    px = data[idx : idx + w * 3 * h]
    grey = 0
    canvas = 0
    sampled = 0
    for i in range(0, len(px) - 2, 3 * 37):  # every 37th pixel: fast, and 20k+ samples at this size
        sampled += 1
        r, g, b = px[i], px[i + 1], px[i + 2]
        if r == 80 and g == 80 and b == 80:
            grey += 1
        if r == CANVAS[0] and g == CANVAS[1] and b == CANVAS[2]:
            canvas += 1
    non_grey = 1.0 - (grey / sampled if sampled else 0.0)
    return w, h, canvas, non_grey


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--disk", required=True)
    ap.add_argument("--kernel", required=True)
    ap.add_argument("--drawing", default="/home/anon/plan.dxf")
    ap.add_argument("--shot", default="e2e-shot.png")
    ap.add_argument("--app-args", default="", help="extra arguments after the drawing, e.g. --dialog help")
    ap.add_argument("--command", default="", help="type this line instead of launching the app (e.g. a script path)")
    ap.add_argument(
        "--click",
        action="append",
        default=[],
        metavar="X,Y",
        help="click that screen pixel after the command and a pause (repeatable): how a screenshot reaches the Start "
        "menu or a dialog, which typing cannot",
    )
    ap.add_argument("--settle", type=float, default=12.0, help="seconds to let the app paint before clicking/screening")
    ap.add_argument(
        "--no-command",
        action="store_true",
        help="type nothing at all: the desktop alone, for a screenshot that clicks the Start menu instead of the terminal",
    )
    ap.add_argument(
        "--no-canvas-check",
        action="store_true",
        help="the evidence is something other than a painted drawing (a terminal, a menu): take the screenshot without "
        "requiring canvas pixels",
    )
    ap.add_argument("--serial", default=None)
    ap.add_argument("--vnc", type=int, default=90)
    ap.add_argument("--keep", action="store_true", help="leave QEMU running for inspection")
    ap.add_argument("--boot-timeout", type=float, default=120.0)
    args = ap.parse_args()

    tmp = tempfile.mkdtemp(prefix="cadcraft-e2e-")
    serial = args.serial or os.path.join(tmp, "serial.log")
    qmp = os.path.join(tmp, "qmp.sock")
    shot = os.path.join(tmp, "shot.ppm")

    qemu = [
        "qemu-system-x86_64", "-machine", "q35", "-enable-kvm", "-cpu", "host", "-m", "2G", "-smp", "2",
        "-kernel", args.kernel,
        "-append", "root=nvme0:1:0 serial_debug",
        "-drive", f"file={args.disk},if=none,format=raw,id=boot-drive",
        "-device", "i82801b11-bridge,id=bridge4",
        "-device", "nvme,serial=deadbeef,drive=boot-drive,bus=bridge4,logical_block_size=4096,physical_block_size=4096",
        "-vga", "std", "-display", "none", "-vnc", f"127.0.0.1:{args.vnc}",
        "-serial", f"file:{serial}",
        "-qmp", f"unix:{qmp},server,nowait",
        "-no-reboot",
    ]
    print("e2e: booting", args.disk)
    proc = subprocess.Popen(qemu)
    try:
        # wait for the desktop: WindowServer prints this once it owns the screen
        deadline = time.time() + args.boot_timeout
        while time.time() < deadline:
            if os.path.exists(serial):
                text = open(serial, "rb").read().decode("utf-8", "replace")
                if "Entering WindowServer main loop" in text:
                    break
                if "PANIC" in text:
                    print("e2e: kernel panic during boot", file=sys.stderr)
                    return 1
            time.sleep(1)
        else:
            print(f"e2e: WindowServer did not start in {args.boot_timeout}s (serial: {serial})", file=sys.stderr)
            return 1

        time.sleep(6)  # the user session (terminal, taskbar) comes up just after WindowServer
        sock, f = qmp_connect(qmp)
        qmp_cmd(f, {"execute": "qmp_capabilities"})
        time.sleep(2)

        # the terminal is focused on a fresh session: open the drawing in a window and let it paint
        print(f"e2e: opening {args.drawing} in a window")
        # `--app-args` is how a screenshot reaches a modal: `--shot` cannot click a menu
        # a long argument list can lose characters across the terminal's line wrap, so a screenshot may hand over a
        # script path instead of the whole command line
        cmd = args.command or f"/bin/cadcraft-serenity {args.drawing} {args.app_args}".rstrip()
        if args.no_command:
            print("e2e: typing nothing (--no-command): the desktop alone")
        else:
            print(f"e2e: typing `{cmd}`")
            type_text(f, cmd)
        time.sleep(args.settle)

        # clicks, in order, each followed by its own pause: the Start menu, then the row in it, then the window it opens
        for spec in args.click:
            try:
                px, py = (int(v) for v in spec.split(","))
            except ValueError:
                print(f"e2e: --click wants X,Y, not {spec!r}", file=sys.stderr)
                return 2
            print(f"e2e: click {px},{py}")
            abs_click(f, px, py)
            time.sleep(2.0)

        screenshot(f, shot)
        w, h, canvas, non_grey = ppm_stats(shot)
        out = args.shot
        subprocess.run(["convert", shot, out], check=False)
        print(f"e2e: screenshot {w}x{h}, {non_grey:.1%} not bare desktop, {canvas} canvas pixels -> {out}")
        if args.no_canvas_check:
            print("e2e: PASS (canvas check skipped)")
            return 0
        # a CadCraft window at any size over half the screen has thousands of canvas pixels; the desktop has none
        if canvas < 500:
            print("e2e: FAIL - no CadCraft canvas in the screenshot", file=sys.stderr)
            print(f"e2e: serial: {serial}", file=sys.stderr)
            return 1
        print("e2e: PASS")
        return 0
    finally:
        if not args.keep:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
        else:
            print(f"e2e: QEMU left running, QMP {qmp}, serial {serial}")
        if not args.keep:
            shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
