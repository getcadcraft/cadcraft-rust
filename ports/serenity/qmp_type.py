#!/usr/bin/env python3
"""QMP keyboard helper for driving a SerenityOS guest from the host.

HMP `sendkey` takes a *qcode* (`a`, `ret`, `spc`, `shift-a`, …), not a character: sending an uppercase letter as
`sendkey L` silently drops the key (measured: `--cmd LINE` arrived as `--cmd`), which is exactly the kind of thing
that turns into an hour of debugging the wrong layer. This sends the right qcode for each character.

    from qmp_type import Guest
    g = Guest("/tmp/serenity-qmp.sock")
    g.type("/bin/cadcraft-serenity /home/anon/plan.dxf --cmd LINE")
    g.key("ret")
"""
import json
import socket
import time

SPECIAL = {
    " ": "spc",
    "\n": "ret",
    "\t": "tab",
    "-": "minus",
    "=": "equal",
    "/": "slash",
    "\\": "backslash",
    ".": "dot",
    ",": "comma",
    ";": "semicolon",
    "'": "apostrophe",
    "[": "bracket_left",
    "]": "bracket_right",
    "`": "backtick",
    "0": "0",
}
SHIFTED = {
    "_": "minus",
    "+": "equal",
    "|": "backslash",
    ":": "semicolon",
    '"': "apostrophe",
    "{": "bracket_left",
    "}": "bracket_right",
    "~": "backtick",
    "!": "1",
    "@": "2",
    "#": "3",
    "$": "4",
    "%": "5",
    "^": "6",
    "&": "7",
    "*": "8",
    "(": "9",
    ")": "0",
    "<": "comma",
    ">": "dot",
    "?": "slash",
}


class Guest:
    def __init__(self, qmp_path, timeout=20.0):
        deadline = time.time() + timeout
        while True:
            try:
                self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                self.sock.connect(qmp_path)
                self.f = self.sock.makefile("rwb")
                self.f.readline()
                break
            except OSError:
                if time.time() > deadline:
                    raise SystemExit(f"qmp: {qmp_path} never appeared")
                time.sleep(0.2)
        self.cmd({"execute": "qmp_capabilities"})

    def cmd(self, obj):
        self.f.write((json.dumps(obj) + "\n").encode())
        self.f.flush()
        while True:
            line = self.f.readline()
            if not line:
                raise SystemExit("qmp: connection closed")
            d = json.loads(line.decode().strip())
            if "return" in d or "error" in d:
                return d

    def hmp(self, command):
        return self.cmd({"execute": "human-monitor-command", "arguments": {"command-line": command}})

    def key(self, name, pause=0.02):
        self.hmp("sendkey " + name)
        time.sleep(pause)

    def char(self, c):
        """One character as the qcode HMP wants (shift applied when needed)."""
        if c in SHIFTED:
            self.key("shift-" + SHIFTED[c])
        elif c in SPECIAL:
            self.key(SPECIAL[c])
        elif c.isupper():
            self.key("shift-" + c.lower())
        elif c.isdigit() or c.islower():
            self.key(c)
        else:
            raise SystemExit(f"qmp_type: no qcode for {c!r}")

    def type(self, text, pause=0.02):
        for c in text:
            self.char(c)
            time.sleep(pause)

    def abs_click(self, px, py, width=1024, height=768, button="left", pause=0.12):
        """A click at a *screen pixel* using the absolute pointer (the guest has a vmmouse, so this is exact,
        unlike `sendkey`/`mouse_move` where the position depends on where the pointer happened to be)."""
        ax = int(px * 0x7FFF / max(width - 1, 1))
        ay = int(py * 0x7FFF / max(height - 1, 1))
        self.cmd({
            "execute": "input-send-event",
            "arguments": {"events": [
                {"type": "abs", "data": {"axis": "x", "value": ax}},
                {"type": "abs", "data": {"axis": "y", "value": ay}},
            ]},
        })
        time.sleep(pause)
        self.cmd({"execute": "input-send-event", "arguments": {"events": [{"type": "btn", "data": {"down": True, "button": button}}]}})
        time.sleep(0.08)
        self.cmd({"execute": "input-send-event", "arguments": {"events": [{"type": "btn", "data": {"down": False, "button": button}}]}})
        time.sleep(pause)

    def abs_move(self, px, py, width=1024, height=768):
        self.cmd({
            "execute": "input-send-event",
            "arguments": {"events": [
                {"type": "abs", "data": {"axis": "x", "value": int(px * 0x7FFF / max(width - 1, 1))}},
                {"type": "abs", "data": {"axis": "y", "value": int(py * 0x7FFF / max(height - 1, 1))}},
            ]},
        })

    def screenshot(self, path):
        self.cmd({"execute": "screendump", "arguments": {"filename": path}})
