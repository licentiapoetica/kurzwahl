#!/usr/bin/env python3
"""Generates the hand-drawn "sketch" skin: qml/skins/sketch/*.svg.

Every shape is a skeleton of points that gets resampled, nudged by a little
smooth noise and drawn as Catmull-Rom curves, so it looks drawn with a mouse.
The random seed is fixed: rerunning the script reproduces the same files.

Usage: scripts/gen-sketch-skin.py
"""

import math
import random
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "qml" / "skins" / "sketch"
INK = "#111111"
rng = random.Random(20261215)


# ---- geometry helpers ------------------------------------------------------

def resample(points, step, closed=False):
    """Inserts points so no segment is longer than `step` (corners are kept)."""
    pts = list(points) + ([points[0]] if closed else [])
    out = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        n = max(1, int(math.hypot(x1 - x0, y1 - y0) / step))
        out.extend((x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n) for i in range(n))
    if not closed:
        out.append(pts[-1])
    return out


def wobble(points, amp):
    """Smooth random displacement: a damped random walk per axis."""
    dx = dy = 0.0
    out = []
    for x, y in points:
        dx = dx * 0.6 + rng.uniform(-amp, amp)
        dy = dy * 0.6 + rng.uniform(-amp, amp)
        out.append((x + dx, y + dy))
    return out


def jitter(points, amp):
    return [(x + rng.uniform(-amp, amp), y + rng.uniform(-amp, amp)) for x, y in points]


def curve(points, closed=False):
    """Catmull-Rom spline through the points, as an SVG path."""
    pts = list(points)
    if closed:
        pts = [pts[-1]] + pts + [pts[0], pts[1]]
    else:
        pts = [pts[0]] + pts + [pts[-1]]
    d = [f"M{pts[1][0]:.1f},{pts[1][1]:.1f}"]
    for i in range(1, len(pts) - 2):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[i + 1], pts[i + 2]
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        d.append(f"C{c1[0]:.1f},{c1[1]:.1f} {c2[0]:.1f},{c2[1]:.1f} {p2[0]:.1f},{p2[1]:.1f}")
    if closed:
        d.append("Z")
    return " ".join(d)


def polyline(points):
    return "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in points)


def stroke(d, width):
    return (f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="{width}" '
            'stroke-linecap="round" stroke-linejoin="round"/>')


def fill(d, color):
    return f'<path d="{d}" fill="{color}" stroke="none"/>'


def svg(w, h, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
            f'viewBox="0 0 {w} {h}">\n' + "\n".join(body) + "\n</svg>\n")


def sketch_box(x0, y0, x1, y1, corner_jitter):
    """A hand-drawn rectangle: uneven corners, ends overshooting the start."""
    c = jitter([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], corner_jitter)
    start = (c[0][0] + (c[1][0] - c[0][0]) * 0.08, c[0][1] + (c[1][1] - c[0][1]) * 0.08)
    end = (c[0][0] + (c[1][0] - c[0][0]) * 0.2, c[0][1] + (c[1][1] - c[0][1]) * 0.2 + 1.5)
    pts = resample([start, c[1], c[2], c[3], c[0], end], 9)
    return curve(wobble(pts, 1.2))


# ---- handwritten glyphs (unit box, y down; "s" = smooth, "p" = sharp) --------

GLYPHS = {
    "1": [("p", [(0.22, 0.32), (0.55, 0.02), (0.58, 1.0)])],
    "2": [("s", [(0.12, 0.28), (0.3, 0.04), (0.68, 0.02), (0.84, 0.28), (0.6, 0.6), (0.14, 0.97)]),
          ("p", [(0.14, 0.97), (0.92, 0.93)])],
    "3": [("s", [(0.14, 0.14), (0.5, 0.0), (0.84, 0.18), (0.56, 0.44), (0.34, 0.48)]),
          ("s", [(0.5, 0.46), (0.9, 0.7), (0.62, 0.99), (0.1, 0.88)])],
    "4": [("p", [(0.62, 0.0), (0.1, 0.66), (0.92, 0.64)]),
          ("p", [(0.68, 0.3), (0.66, 1.0)])],
    "5": [("p", [(0.86, 0.03), (0.3, 0.04), (0.22, 0.46)]),
          ("s", [(0.22, 0.46), (0.56, 0.38), (0.88, 0.62), (0.68, 0.94), (0.16, 0.94)])],
    "6": [("s", [(0.78, 0.02), (0.36, 0.24), (0.14, 0.66), (0.36, 0.98), (0.76, 0.9),
                 (0.82, 0.6), (0.46, 0.5), (0.16, 0.66)])],
    "7": [("p", [(0.1, 0.06), (0.9, 0.04), (0.36, 1.0)])],
    "8": [("s", [(0.52, 0.47), (0.2, 0.26), (0.46, 0.0), (0.8, 0.2), (0.52, 0.47),
                 (0.14, 0.74), (0.46, 1.0), (0.86, 0.76), (0.5, 0.48)])],
    "9": [("s", [(0.82, 0.28), (0.5, 0.02), (0.16, 0.24), (0.38, 0.52), (0.8, 0.36)]),
          ("p", [(0.82, 0.18), (0.74, 1.0)])],
    "0": [("s", [(0.5, 0.0), (0.12, 0.26), (0.12, 0.76), (0.5, 1.0), (0.88, 0.74),
                 (0.86, 0.22), (0.46, 0.02)])],
    "*": [("p", [(0.5, 0.22), (0.5, 0.8)]),
          ("p", [(0.22, 0.36), (0.78, 0.66)]),
          ("p", [(0.78, 0.36), (0.22, 0.66)])],
    "#": [("p", [(0.4, 0.08), (0.3, 0.94)]),
          ("p", [(0.74, 0.08), (0.64, 0.94)]),
          ("p", [(0.08, 0.36), (0.94, 0.33)]),
          ("p", [(0.04, 0.68), (0.9, 0.65)])],
    "+": [("p", [(0.5, 0.2), (0.48, 0.82)]),
          ("p", [(0.16, 0.52), (0.84, 0.5)])],
}
NAMES = {"*": "star", "#": "hash", "+": "plus"}
DISPLAY_CHARS = "0123456789*#+"
VARIANTS = 3


def glyph(ch, cx, cy, height, width, pen=2.3):
    out = []
    tilt = math.radians(rng.uniform(-6, 6))
    for kind, pts in GLYPHS[ch]:
        pts = [((x - 0.5) * width, (y - 0.5) * height) for x, y in jitter(pts, 0.025)]
        pts = [(cx + x * math.cos(tilt) - y * math.sin(tilt), cy + x * math.sin(tilt) + y * math.cos(tilt)) for x, y in pts]
        if kind == "s":
            out.append(stroke(curve(pts), pen))
        else:
            out.append(stroke(polyline(wobble(resample(pts, 6), 0.35)), pen))
    return out


# ---- the pieces ------------------------------------------------------------

def key(ch):
    w, h = 100, 66
    body = [stroke(sketch_box(8, 8, w - 8, h - 8, 7.5), 2.3)]
    body += glyph(ch, w / 2 + rng.uniform(-4, 4), h / 2 + rng.uniform(-1, 3), 34, 23)
    return svg(w, h, body)


def display():
    w, h = 260, 72
    box = sketch_box(5, 6, w - 6, h - 6, 3)
    return svg(w, h, [fill(box, "#e8e8e8"), stroke(box, 2.4)])


def backspace():
    w, h = 72, 56
    outline = jitter([(6, 28), (24, 8), (66, 9), (65, 47), (23, 48)], 1.2)
    pts = resample(outline + [outline[0], ((outline[0][0] + outline[1][0]) / 2, (outline[0][1] + outline[1][1]) / 2 - 1)], 7)
    body = [stroke(polyline(wobble(pts, 0.5)), 2.4)]
    body.append(stroke(curve(jitter([(34, 18), (44, 28), (54, 39)], 1)), 2.4))
    body.append(stroke(curve(jitter([(55, 17), (45, 28), (33, 39)], 1)), 2.4))
    return svg(w, h, body)


# Handset outline: horizontal, handle arched up, ear- and mouthpiece hanging down.
HANDSET = [(-1.0, 0.26), (-1.02, -0.04), (-0.9, -0.24), (-0.5, -0.37), (0.0, -0.41), (0.5, -0.37),
           (0.9, -0.24), (1.02, -0.04), (1.0, 0.26), (0.56, 0.27), (0.55, 0.02), (0.3, -0.1),
           (0.0, -0.13), (-0.3, -0.1), (-0.55, 0.02), (-0.56, 0.27)]


def handset(color, angle_deg, w, h, scale):
    a = math.radians(angle_deg)
    cx, cy = w / 2, h / 2

    def place(pts, dx=0.0, dy=0.0):
        return [(cx + dx + scale * (x * math.cos(a) - y * math.sin(a)),
                 cy + dy + scale * (x * math.sin(a) + y * math.cos(a))) for x, y in pts]

    # Coloured in a bit carelessly: the fill is its own wobbly shape, slightly off.
    colour = curve(jitter(place(HANDSET, 2.5, 2), 1.6), closed=True)
    outline = curve(wobble(place(HANDSET), 0.5), closed=True)
    return svg(w, h, [fill(colour, color), stroke(outline, 2.6)])


def char(ch):
    """A handwritten character for the number display (40×56, glyph centred)."""
    return svg(40, 56, glyph(ch, 20 + rng.uniform(-1.5, 1.5), 28 + rng.uniform(-2, 2), 42, 27, 3.6))


def arc(cx, cy, r, a0, a1, n=7):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / (n - 1))),
             cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / (n - 1)))) for i in range(n)]


def speaker():
    body = jitter([(8, 21), (17, 21), (30, 9), (31, 47), (17, 35), (8, 35)], 0.8)
    out = [stroke(polyline(wobble(resample(body + [body[0], body[1]], 5), 0.4)), 2.4)]
    out.append(stroke(curve(jitter(arc(31, 28, 9, -50, 50, 5), 0.6)), 2.4))
    out.append(stroke(curve(jitter(arc(31, 28, 17, -48, 48, 7), 0.8)), 2.4))
    return svg(56, 56, out)


def microphone():
    capsule = arc(28, 13, 7, 180, 360, 6) + arc(28, 26, 7, 0, 180, 6)
    out = [stroke(curve(jitter(capsule, 0.5), closed=True), 2.4)]
    out.append(stroke(curve(jitter(arc(28, 25, 13, 5, 175, 8), 0.7)), 2.4))
    out.append(stroke(polyline(jitter([(28, 38), (28, 47)], 0.6)), 2.4))
    out.append(stroke(polyline(wobble(resample(jitter([(18, 48), (38, 47)], 0.6), 4), 0.4)), 2.4))
    return svg(56, 56, out)


def strike():
    """Red scribble across an icon: muted."""
    line = wobble(resample([(7, 9), (49, 48)], 5), 0.6)
    back = wobble(resample([(47, 45), (9, 11)], 5), 0.6)
    return svg(56, 56, [f'<path d="{curve(line + back)}" fill="none" stroke="#e01010" stroke-width="3.2" '
                        'stroke-linecap="round" stroke-linejoin="round"/>'])


def track():
    return svg(300, 28, [stroke(sketch_box(6, 7, 294, 21, 1.5), 2.2)])


def track_fill():
    """Pencil hatching for the filled part of a slider."""
    pts = []
    x = 8.0
    while x < 292:
        pts += [(x, 9.5), (x + 3.5, 18.5)]
        x += 7
    return svg(300, 28, [f'<path d="{polyline(jitter(pts, 0.9))}" fill="none" stroke="#3a3a3a" '
                         'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>'])


def knob():
    turns = [(20 + (13 + rng.uniform(-1, 1)) * math.cos(t), 20 + (13 + rng.uniform(-1, 1)) * math.sin(t))
             for t in (i * 2 * math.pi / 10 - 1.2 for i in range(13))]
    d = curve(turns)
    return svg(40, 40, [fill(d, "white"), stroke(d, 2.4)])


def gear():
    w = h = 72
    cx, cy, teeth = 36, 36, 8
    pts = []
    for i in range(teeth):
        a = i * 2 * math.pi / teeth
        step = 2 * math.pi / teeth
        for da, r in ((-0.3, 20), (-0.17, 30), (0.17, 30), (0.3, 20)):
            pts.append((cx + r * math.cos(a + da * step), cy + r * math.sin(a + da * step)))
    pts = jitter(pts, 0.9)
    outline = polyline(wobble(resample(pts + [pts[0], pts[1]], 5), 0.3))
    hole = [(cx + 9 * math.cos(t / 9 * 2 * math.pi), cy + 9 * math.sin(t / 9 * 2 * math.pi)) for t in range(10)]
    return svg(w, h, [stroke(outline, 2.4), stroke(curve(jitter(hole, 0.8)), 2.4)])


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    files = {f"key-{NAMES.get(ch, ch)}.svg": key(ch) for ch in "123456789*0#"}
    files["display.svg"] = display()
    files["backspace.svg"] = backspace()
    files["call.svg"] = handset("#1ee81e", 225, 92, 80, 44)
    files["hangup.svg"] = handset("#ee1111", 0, 110, 60, 46)
    files["gear.svg"] = gear()
    files["speaker.svg"] = speaker()
    files["mic.svg"] = microphone()
    files["strike.svg"] = strike()
    files["track.svg"] = track()
    files["track-fill.svg"] = track_fill()
    files["knob.svg"] = knob()
    for ch in DISPLAY_CHARS:
        for v in range(VARIANTS):
            files[f"char-{NAMES.get(ch, ch)}-{v}.svg"] = char(ch)
    for name, text in files.items():
        (OUT / name).write_text(text)
    print(f"wrote {len(files)} files to {OUT}")


if __name__ == "__main__":
    main()
