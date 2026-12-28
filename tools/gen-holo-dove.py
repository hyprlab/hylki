# Builds data/holo/dove.mesh, the mourning dove in Holo Mode's Winter Woods.
#
#   blender -b --factory-startup --python tools/gen-holo-dove.py -- \
#       data/holo/dove.mesh
#
# holo_bird.py says how a bird is built and what the file is like.

import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from holo_bird import DOWN, SOFT, TAIL, VANE, WINGS, Bird, col, lay, step

# Points are read off a side view, in pixels; the bird stands there with its
# back at 30 degrees. A wing of 145 mm sets the scale. From the rump to the
# bill.
SECTIONS = [
    (222, 528, 250, 572, 26, 0.50),
    (262, 480, 312, 610, 62, 0.50),
    (330, 405, 395, 640, 99, 0.50),
    (396, 345, 488, 634, 121, 0.51),
    (450, 303, 572, 586, 125, 0.52),
    (489, 263, 634, 500, 115, 0.52),
    (514, 233, 649, 408, 95, 0.52),
    (537, 204, 641, 325, 74, 0.52),
    (560, 170, 637, 264, 55, 0.52),
    (580, 137, 645, 224, 43.5, 0.52),
    (598, 106, 664, 194, 38.5, 0.54),
    (627, 83, 687, 176, 37.5, 0.55),
    (664, 71, 708, 166, 34, 0.56),
    (699, 82, 720, 160, 26, 0.58),
    (721, 107, 726, 154, 16.5, 0.60),
    (731, 131, 731, 148, 7, 0.50),
]
EYE_AT, EAR_AT = (672, 114), (634, 157)
# The brow over the eye, the cheek below it, and the lore before it.
MARKS = [(EYE_AT, 5.2, 0.9), ((652, 140), 6.0, 0.5), ((706, 128), 3.6, -0.7)]
dove = Bird(11, 0.2675e-3, (440.0, 470.0), math.radians(30), SECTIONS, MARKS, (4.5, 10.6), (655, 125))


# ---- The paint ----

def paint(u, a, p, luck):
    """The color of a feather there, linear."""
    c = np.cos(a)
    back, belly = step(-0.05, 0.75, c), step(0.05, -0.65, c)
    tan, rosy, gray = col(0.41, 0.250, 0.165), col(0.445, 0.268, 0.188), col(0.215, 0.158, 0.118)
    cream, crown, throat = col(0.55, 0.415, 0.280), col(0.285, 0.198, 0.145), col(0.58, 0.385, 0.255)
    base = np.repeat(rosy, len(u), 0)
    base = lay(base, cream, step(4.6, 2.4, u) * (0.35 + 0.65 * belly))
    base = lay(base, gray, back * step(8.8, 6.6, u))
    head = step(8.6, 10.2, u)
    base = lay(base, tan, head)
    base = lay(base, crown, back * step(7.4, 9.0, u) * (1 - 0.45 * step(12.4, 14.0, u)))
    base = lay(base, throat, head * belly)
    # Slate on the hind neck, and a patch at its side that shines pink.
    base = lay(base, col(0.235, 0.205, 0.195), 0.55 * step(0.35, 0.95, c) * step(6.6, 7.6, u) * step(9.8, 8.6, u))
    shine = np.exp(-((u - 7.75) / 0.55) ** 2 - ((np.abs((a + np.pi) % (2 * np.pi) - np.pi) - 1.30) / 0.34) ** 2)
    base = lay(base, col(0.50, 0.215, 0.245), 0.50 * shine * step(0.15, 0.6, luck))
    # The spot under the ear, and a thin line behind the eye.
    far = p - dove.seen(*EAR_AT)
    ear = step(1.25, 0.75, np.hypot((far[:, 0] * dove.co - far[:, 2] * dove.si) / 5.2e-3, (far[:, 0] * dove.si + far[:, 2] * dove.co) / 1.9e-3)) * (np.abs(p[:, 1]) > 4e-3)
    base = lay(base, col(0.018, 0.016, 0.020), 0.93 * ear)
    return base * (0.955 + 0.09 * np.asarray(luck))[:, None]


dove.under(paint, [[0.40, 0.27, 0.18]] * 2)
dove.feathers(paint, [9.0, 9.0, 8.8, 8.4, 7.8, 7.0, 6.4, 5.6, 4.7, 3.8, 3.1, 2.8, 2.7, 2.5, 2.3, 2.0], EYE_AT, 3.5e-3)
dove.eyes(EYE_AT, 4.6e-3, 3.55e-3, [0.014, 0.009, 0.007], [0.33, 0.44, 0.49], (2.75e-3, 0.90e-3))
# The bill, thin and bent at its tip, with a soft swelling over the nostrils.
DARK, PINK = [0.052, 0.050, 0.058], [0.20, 0.125, 0.125]
dove.bill([(711, 143), (729, 149), (744, 157), (757, 168), (768, 185)], [8.0, 7.4, 6.4, 5.4, 1.0], [13.0, 11.0, 8.4, 6.6, 1.0], 1, DARK, PINK)
dove.bill([(708, 148.5), (726, 154.5), (740.5, 162), (753, 171.5), (763.5, 181.5)], [6.4, 5.4, 4.6, 3.4, 0.8], [12.0, 10.0, 7.4, 5.4, 0.8], -1, DARK, PINK)

# ---- The folded wings ----

LOW = [(596, 338), (597, 385), (580, 430), (540, 468), (490, 499), (435, 526), (375, 548), (310, 570), (240, 594), (170, 611), (98, 622)]
HIGH = [(585, 322), (545, 301), (500, 293), (455, 301), (410, 322), (366, 352), (322, 388), (276, 430), (228, 475), (168, 533), (92, 614)]
dove.lies(LOW, HIGH, lambda p, q: np.interp(p, [0, 0.45, 0.62, 0.8, 1.0], [0, 24e-3, 21e-3, 14.5e-3, 6.5e-3]) * (1 - 0.30 * q),
          lambda p, q: 3.4e-3 * step(0.0, 0.22, p) * step(1.05, 0.45, p) * np.sin(np.pi * np.clip(q * 0.86 + 0.10, 0, 1)) ** 0.7 + 0.9e-3)
rng, plume, about = dove.rng, dove.plume, dove.about

COVER, DARK = [0.232, 0.168, 0.124], [0.092, 0.074, 0.066]
first = len(dove.sheets)
# What lies under them, so that nothing shows between two.
t, v = np.meshgrid(np.linspace(0.02, 0.70, 14), np.linspace(0.04, 0.96, 9), indexing="ij")
# Its lower edge draws back to the tip as the feathers over it do.
v = 0.96 - (0.96 - v) * (1 - 0.42 * step(0.34, 0.66, t))
dove.sheet(WINGS, dove.wing(t, v) - dove.wing_out(t, v) * 0.9e-3, dove.wing_out(t, v), DOWN, 0.4, 0.5, np.array(COVER) * 0.45, 0.4)
# The hand's, the longest lowest.
for i in range(9):
    f = i / 8
    plume((0.34 + 0.02 * f, 0.10 + 0.24 * f), (1.0 - 0.27 * f, 0.42 + 0.22 * f), 4.4e-3 + 0.9e-3 * f, VANE, about(DARK, 0.06), (-0.4, 0.55 + 0.35 * f), rim=[0.40, 0.33, 0.27])
# The arm's.
for i in range(8):
    f = i / 7
    plume((0.24, 0.10 + 0.46 * f), (0.60 + 0.12 * f, 0.10 + 0.44 * f), 5.6e-3, VANE, about([0.150, 0.118, 0.098], 0.06), (-0.4, 1.0 + 0.25 * f), rim=[0.27, 0.225, 0.19])
# The broad ones nearest to the body, over them.
for i in range(6):
    f = i / 5
    plume((0.26 + 0.05 * f, 0.50 + 0.36 * f), (0.72 + 0.15 * math.sin(math.pi * (0.25 + 0.6 * f)), 0.44 + 0.42 * f), 7.4e-3, VANE, about([0.205, 0.152, 0.116], 0.06), (-0.3, 1.55 + 0.2 * f), rim=[0.33, 0.265, 0.21])
# Rows of covers, the smaller the nearer to the bend of the wing.
for row, (at, long, half, many) in enumerate([(0.225, 0.235, 5.4, 10), (0.165, 0.175, 4.5, 12), (0.120, 0.135, 3.7, 13), (0.080, 0.110, 3.1, 14), (0.045, 0.090, 2.7, 14), (0.015, 0.075, 2.3, 13), (-0.01, 0.06, 2.0, 12)]):
    for i in range(many):
        f = (i + 0.5 * (row % 2) + rng.uniform(-0.12, 0.12)) / many
        p = at + 0.020 * math.sin(math.pi * f)
        gray_ = np.array([0.196, 0.166, 0.147]) + (np.array(COVER) - [0.196, 0.166, 0.147]) * step(0.22, 0.62, f)
        plume((max(p, 0.0), 0.03 + 0.95 * f), (p + long * (0.92 + 0.16 * rng.random()), 0.02 + 0.93 * f), half * 1e-3, DOWN, about(gray_), (-0.3, 1.45))
# And those of the shoulder, along the back.
for i in range(16):
    f = i / 15
    p = 0.10 + 0.40 * f
    q = 0.94 - 0.13 * (i % 2)
    plume((p, q), (p + 0.150 + 0.03 * rng.random(), q - 0.01), 6.0e-3 * (0.75 + 0.35 * f), DOWN, about(COVER), (-0.1, 1.95))
# Black spots, on some of the broad ones and of the shoulder's.
for p, q, long, half in [(0.40, 0.86, 0.050, 3.0), (0.47, 0.72, 0.055, 3.3), (0.545, 0.84, 0.060, 3.3), (0.56, 0.62, 0.060, 3.4), (0.64, 0.73, 0.065, 3.4), (0.68, 0.57, 0.055, 2.8), (0.34, 0.66, 0.036, 2.2), (0.43, 0.53, 0.036, 2.2), (0.73, 0.66, 0.050, 2.6)]:
    plume((p, q), (p + long, q - 0.005), half * 1e-3, DOWN, [0.014, 0.013, 0.016], (2.0, 2.15), shape=([0.0, 0.2, 0.5, 0.8, 1.0], [0.35, 0.9, 1.0, 0.8, 0.25]))
dove.mirror(WINGS, first)

# ---- The tail ----

first = len(dove.sheets)
for i in range(6, 0, -1):
    f = (i - 1) / 5
    long = 0.144 * (1 - 0.40 * f ** 1.15)
    half = 6.9e-3 * (1 - 0.12 * f)
    for side in (1, -1):
        ts, ws = [0.0, 0.12, 0.35, 0.60, 0.76, 0.88, 0.96, 1.0], [0.50, 0.72, 0.95, 1.0, 0.86, 0.60, 0.32, 0.06]
        t, v = np.meshgrid(ts, [-1, -0.5, 0, 0.5, 1.0], indexing="ij")
        w = np.interp(t, ts, ws)
        turn = side * (0.012 + 0.050 * f)
        x = 0.016 - t * (long + 0.016)
        y = side * (1.2e-3 + 4.6e-3 * f) - np.sin(turn) * x + v * w * half
        z = 1.9e-3 * (1 - f) - 0.45e-3 * f * f - (v * w) ** 2 * 1.1e-3 - 2.4e-3 * t * t + (0.25e-3 if side > 0 else 0)
        n = np.stack([np.full_like(t, 0.03), 0.22 * v * w, np.ones_like(t)], -1)
        color = np.array([0.205, 0.158, 0.128])[None, None] * np.ones((*t.shape, 1)) * rng.uniform(0.94, 1.06)
        if i > 1:
            # A black band on the outer ones, and white beyond it.
            band = step(0.50, 0.60, t) * step(0.78, 0.70, t)
            color = color * (1 - 0.88 * band[..., None])
            color = color + (np.array([0.70, 0.68, 0.65]) - color) * (step(0.72, 0.80, t) * (0.35 + 0.65 * f))[..., None]
        dove.sheet(TAIL, np.stack([x, y, z], -1), n, VANE, 0.92, v, color, t)
# Covers over its root, above and below.
for i in range(34):
    up = 1 if i % 2 else -1
    f, back = rng.uniform(-1, 1), rng.uniform(0, 1)
    ts, ws = SOFT
    t, v = np.meshgrid(ts, [-1, -0.5, 0, 0.5, 1.0], indexing="ij")
    w = np.interp(t, ts, ws)
    long, half = rng.uniform(0.024, 0.034), 4.0e-3
    x = 0.022 - 0.026 * back - t * long
    y = f * 7.5e-3 * (1 - 0.35 * t) + v * w * half
    high = (6.8e-3 if up > 0 else 7.6e-3) * (1 - 0.5 * f * f) * (1 - 0.62 * np.clip((0.022 - x) / 0.055, 0, 1)) + 0.3e-3 * back
    z = up * high - 0.5e-3 - 0.4e-3 * up * (v * w) ** 2
    n = np.stack([np.full_like(t, -0.25 * 1), f * 0.5 + 0.2 * v, np.full_like(t, float(up))], -1)
    dove.sheet(TAIL, np.stack([x, y, z], -1), n, DOWN, 0.85, v, about([0.215, 0.160, 0.122] if up > 0 else [0.58, 0.45, 0.32]), t)

dove.write(sys.argv[sys.argv.index("--") + 1])
