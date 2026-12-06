#!/usr/bin/env python3
"""Emit sample/plan.dxf — a small floor plan used as the app's demo drawing and as a load fixture.

Hand-written DXF on purpose: no CAD library, no binary asset, and the repository stays self-contained. The plan is
metric (millimetres), drawn on three layers so the renderer's colour path is exercised:
  WALLS   walls and door jambs      (heavy)
  FURN    furniture outlines        (light)
  TEXT    room labels and the title block
"""
import math

E = []  # (code, value) pairs of the ENTITIES section


def line(x1, y1, x2, y2, layer="WALLS"):
    E.extend([(0, "LINE"), (8, layer), (10, f"{x1:.3f}"), (20, f"{y1:.3f}"), (11, f"{x2:.3f}"), (21, f"{y2:.3f}")])


def rect(x1, y1, x2, y2, layer="WALLS"):
    line(x1, y1, x2, y1, layer)
    line(x2, y1, x2, y2, layer)
    line(x2, y2, x1, y2, layer)
    line(x1, y2, x1, y1, layer)


def circle(cx, cy, r, layer="FURN"):
    E.extend([(0, "CIRCLE"), (8, layer), (10, f"{cx:.3f}"), (20, f"{cy:.3f}"), (40, f"{r:.3f}")])


def arc(cx, cy, r, a0, a1, layer="WALLS"):
    E.extend([
        (0, "ARC"), (8, layer),
        (10, f"{cx:.3f}"), (20, f"{cy:.3f}"), (40, f"{r:.3f}"),
        (50, f"{a0:.3f}"), (51, f"{a1:.3f}"),
    ])


def text(x, y, h, s, layer="TEXT", rot=0.0):
    E.extend([(0, "TEXT"), (8, layer), (10, f"{x:.3f}"), (20, f"{y:.3f}"), (40, f"{h:.3f}"), (50, f"{rot:.3f}"), (1, s)])


# --- shell: 8.0 x 5.4 m, 200 mm walls, drawn as the wall centre lines plus inner faces
W, H, T = 8000.0, 5400.0, 200.0
rect(0, 0, W, H)                       # outer
rect(T, T, W - T, H - T)               # inner
# interior wall at x = 4800 with a 900 mm door opening at y = 1200..2100
line(4800, T, 4800, 1200)
line(4800, 2100, 4800, H - T)
# door leaf and swing arc
line(4800, 2100, 3900, 2100)
arc(4800, 2100, 900, 180, 270)
# windows: two 1600 mm openings in the north wall
for x0 in (1200.0, 5200.0):
    line(x0, H - T, x0, H)
    line(x0 + 1600, H - T, x0 + 1600, H)
# --- furniture: a sofa, a table with chairs, a bed
rect(600, 3400, 3000, 4300, "FURN")
line(600, 3850, 3000, 3850, "FURN")
rect(5400, 600, 7400, 2600, "FURN")     # bed
text(5450, 3700, 120, "TABLE")
rect(5400, 3100, 7000, 3600, "FURN")    # table
for cx, cy in ((5450, 3150), (6950, 3150), (5450, 3550), (6950, 3550)):
    circle(cx, cy, 180)
circle(3400, 2800, 700)                 # round table in the living room
# --- labels
text(400, 2600, 160, "LIVING 4.6 x 5.2")
# a rotated label down the living room's west wall: what a real plan does for narrow rooms
text(300, 1000, 130, "BALCONY 1.2 WIDE", rot=90.0)
text(5500, 4450, 130, "BEDROOM 2.6 x 3.2")
text(400, 5020, 130, "PLAN 1:50   ALL DIMENSIONS IN MM")
text(6000, 4980, 110, "N")
# north arrow
line(6050, 4870, 6050, 4760, "TEXT")
line(6050, 4870, 6000, 4790, "TEXT")
line(6050, 4870, 6100, 4790, "TEXT")

header = [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1015"), (9, "$INSUNITS"), (70, 4), (0, "ENDSEC")]
tables = [
    (0, "SECTION"), (2, "TABLES"),
    (0, "TABLE"), (2, "LAYER"), (70, 3),
    (0, "LAYER"), (2, "WALLS"), (70, 0), (62, 7), (6, "CONTINUOUS"),
    (0, "LAYER"), (2, "FURN"), (70, 0), (62, 8), (6, "CONTINUOUS"),
    (0, "LAYER"), (2, "TEXT"), (70, 0), (62, 2), (6, "CONTINUOUS"),
    (0, "ENDTAB"), (0, "ENDSEC"),
]
out = []
for code, value in header + tables + [(0, "SECTION"), (2, "ENTITIES")] + E + [(0, "ENDSEC"), (0, "EOF")]:
    out.append(str(code))
    out.append(str(value))

with open("plan.dxf", "w", encoding="ascii", newline="\n") as f:
    f.write("\n".join(out) + "\n")
print(f"plan.dxf: {len(E)} entity records, {len(out) // 2} group codes")
