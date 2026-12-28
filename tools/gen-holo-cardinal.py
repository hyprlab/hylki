# Builds data/holo/cardinal.mesh and hen.mesh, the red cardinal and its brown
# hen in Holo Mode's Winter Woods.
#
#   blender -b --factory-startup --python tools/gen-holo-cardinal.py -- \
#       data/holo/cardinal.mesh data/holo/hen.mesh
#
# holo_bird.py says how a bird is built and what the file is like.

import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from holo_bird import CREST, DOWN, SOFT, TAIL, VANE, WINGS, Bird, col, lay, step, through, unit

# Points are read off a side view, in pixels; the bird stands there with its
# back at 22 degrees. A wing of 93 mm sets the scale. From the rump to the
# bill.
SECTIONS = [
    (655, 768, 672, 822, 34, 0.50),
    (742, 742, 782, 876, 82, 0.50),
    (848, 690, 890, 930, 134, 0.51),
    (960, 638, 1010, 972, 178, 0.52),
    (1066, 572, 1138, 984, 204, 0.53),
    (1152, 510, 1278, 942, 211, 0.53),
    (1204, 447, 1400, 866, 202, 0.53),
    (1240, 392, 1490, 765, 180, 0.53),
    (1276, 344, 1527, 662, 152, 0.53),
    (1316, 310, 1541, 580, 128, 0.53),
    (1355, 284, 1546, 510, 112, 0.54),
    (1402, 272, 1536, 468, 101, 0.55),
    (1455, 282, 1518, 450, 87, 0.56),
    (1494, 304, 1508, 436, 68, 0.56),
    (1518, 332, 1518, 422, 46, 0.55),
    (1531, 358, 1530, 398, 20, 0.50),
]
SIZES = [7.4, 7.4, 7.4, 7.2, 6.8, 6.4, 5.9, 5.3, 4.7, 4.1, 3.5, 3.1, 2.8, 2.5, 2.2, 2.0]
EYE_AT = (1411, 370)
# The brow over the eye, the cheek below it, and the lore before it.
MARKS = [(EYE_AT, 4.6, 0.7), ((1392, 425), 6.0, 0.9), ((1470, 378), 3.4, -0.5)]
MM = 0.132e-3


def near_line(x, y, a, b):
    """How far points of the side view are from a line between two."""
    (ax, ay), (bx, by) = a, b
    t = np.clip(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2), 0, 1)
    return np.hypot(x - ax - t * (bx - ax), y - ay - t * (by - ay))


class Coat:
    """What color it is where."""

    def __init__(self, bird, hen):
        self.bird, self.hen = bird, hen
        if hen:
            self.breast, self.belly, self.back, self.gray = [0.460, 0.285, 0.145], [0.500, 0.385, 0.245], [0.205, 0.150, 0.102], [0.260, 0.205, 0.150]
            self.crown, self.cheek, self.rump, self.mask = [0.255, 0.170, 0.105], [0.330, 0.225, 0.135], [0.235, 0.165, 0.110], [0.070, 0.056, 0.050]
            self.crest, self.tuft = [0.240, 0.160, 0.100], [0.400, 0.058, 0.030]
            self.edge, self.web, self.point = [0.330, 0.058, 0.040], [0.080, 0.050, 0.042], [0.150, 0.112, 0.090]
            self.cover, self.small, self.third = [0.265, 0.082, 0.058], [0.215, 0.140, 0.100], [0.150, 0.098, 0.075]
            self.tail, self.tail_in = [0.300, 0.056, 0.038], [0.130, 0.048, 0.038]
            self.bill, self.gape = [0.720, 0.110, 0.045], [0.560, 0.080, 0.040]
        else:
            self.breast, self.belly, self.back, self.gray = [0.515, 0.036, 0.026], [0.515, 0.052, 0.038], [0.274, 0.056, 0.056], [0.290, 0.165, 0.130]
            self.crown, self.cheek, self.rump, self.mask = [0.448, 0.029, 0.023], [0.548, 0.040, 0.026], [0.332, 0.065, 0.067], [0.007, 0.006, 0.007]
            self.crest, self.tuft = [0.440, 0.029, 0.023], [0.390, 0.025, 0.023]
            self.edge, self.web, self.point = [0.357, 0.050, 0.045], [0.060, 0.026, 0.022], [0.170, 0.108, 0.084]
            self.cover, self.small, self.third = [0.290, 0.054, 0.052], [0.274, 0.074, 0.079], [0.165, 0.070, 0.052]
            self.tail, self.tail_in = [0.324, 0.040, 0.038], [0.180, 0.026, 0.019]
            self.bill, self.gape = [0.740, 0.150, 0.045], [0.600, 0.085, 0.035]

    def __call__(self, u, a, p, luck):
        """The color of a feather there, linear."""
        bird, luck = self.bird, np.asarray(luck, float)
        c = np.cos(a)
        back, belly = step(-0.10, 0.60, c), step(-0.10, -0.80, c)
        of = lambda v: col(*v)
        base = np.repeat(of(self.breast), len(u), 0)
        base = lay(base, of(self.belly), belly * step(7.0, 3.5, u) + (0.35 * step(3.0, 1.0, u)))
        # Gray along the edges of those on its back.
        base = lay(base, of(self.back), back * step(10.2, 7.6, u))
        base = lay(base, of(self.gray), back * step(9.8, 7.6, u) * step(2.2, 3.6, u) * step(0.45, 0.85, luck) * 0.75)
        base = lay(base, of(self.rump), back * step(3.4, 1.6, u) * 0.8)
        head = step(8.4, 10.0, u)
        base = lay(base, of(self.cheek), head * (1 - 0.6 * belly))
        base = lay(base, of(self.crown), head * back)
        # The mask: from the eye to the bill, a line over that, and a bib.
        x = bird.mid[0] + (p[:, 0] * bird.co - p[:, 2] * bird.si) / bird.mm
        y = bird.mid[1] - (p[:, 0] * bird.si + p[:, 2] * bird.co) / bird.mm
        ragged = 9 * (luck - 0.5)
        reach = [(near_line(x, y, (1545, 340), (1448, 364)), 17), (near_line(x, y, (1492, 385), (1500, 470)), 33), (near_line(x, y, (1522, 450), (1530, 520)), 42)]
        mask = np.max([step(r + 7, r - 6, d + ragged) for d, r in reach], 0)
        base = lay(base, of(self.mask), mask * (0.80 if self.hen else 0.985))
        return base * (0.84 + 0.30 * luck)[:, None]


def crest(bird, coat):
    """Long thin feathers from the whole crown toward one ragged peak."""
    rng = bird.rng
    roots = [(1524, 344), (1507, 312), (1482, 294), (1452, 284), (1420, 278), (1385, 279), (1348, 293), (1318, 316)]
    tips = [(1486, 214), (1462, 168), (1425, 108), (1380, 64), (1346, 106), (1320, 168), (1302, 222), (1284, 272)]
    ts, ws = [0.0, 0.22, 0.45, 0.68, 0.88, 1.0], [0.75, 1.0, 0.92, 0.66, 0.34, 0.05]
    many = 210
    for i in range(many):
        # The short ones first, the long ones over them.
        layer = (i % 5) / 4
        f = np.clip((i / many * 13.37 + rng.uniform(-0.03, 0.03)) % 1.0, 0, 1) * 7
        side = 1 if i % 2 else -1
        off = abs(rng.normal(0, 0.45)) if i % 3 else 1.1 * rng.random()
        off = min(off, 1.25)
        x, y = through(np.array(roots, float), f)
        root = bird.seen(x, y + 34 * off * off)
        root[1] = side * 5.6e-3 * off
        x, y = through(np.array(tips, float), f + rng.uniform(-0.25, 0.25))
        end = bird.seen(x + rng.uniform(-7, 7), y + rng.uniform(-9, 9))
        end[1] = side * 1.0e-3 * off + rng.normal(0, 0.5e-3)
        long = 0.62 + 0.38 * layer ** 0.7
        long *= rng.uniform(0.84, 1.04) * (1 - 0.13 * off)
        t, v = np.meshgrid(ts, [-1, -0.4, 0.4, 1.0], indexing="ij")
        w = np.interp(t, ts, ws)
        way = end - root
        # A little bent back, as from the wind of its own way.
        bent = np.array([-1.0, 0, -0.25]) * 0.9e-3
        line = root + way * (t * long)[..., None] + bent * (np.sin(np.pi * t) * -1.0 + t * t * 1.4)[..., None]
        ahead = unit(way)
        front = bird.seen(bird.mid[0] + 80, bird.mid[1] - 30) - bird.seen(*bird.mid)
        out = unit(unit(front) * max(0.05, 0.9 - 0.20 * f) * (1.15 - 0.8 * min(off, 1)) + np.array([0, side * (0.25 + 0.9 * min(off, 1)), 0]))
        across = unit(np.cross(out, ahead))
        out = np.cross(ahead, across)
        half = 1.55e-3 * rng.uniform(0.8, 1.15)
        pts = line + across * (v * w * half)[..., None] + out * ((0.25 + 0.5 * layer) * 1e-3 * (1 - 0.5 * t) - v * v * w * 0.25e-3)[..., None]
        n = unit(out + across * (0.35 * v)[..., None])
        much = step(0.30, 0.75, t) if coat.hen else step(0.2, 1.0, t)
        tint = np.array(coat.crest) + (np.array(coat.tuft) - np.array(coat.crest)) * much[..., None]
        bird.sheet(CREST, pts, n, DOWN, 0.95, v, tint * rng.uniform(0.84, 1.14), 0.35 + 0.6 * t)


# ---- The folded wings ----

LOW = [(1326, 655), (1318, 722), (1282, 785), (1218, 832), (1130, 864), (1040, 882), (950, 891), (865, 897), (790, 902), (720, 907), (648, 912)]
HIGH = [(1300, 610), (1235, 578), (1165, 570), (1090, 585), (1020, 610), (950, 641), (880, 672), (812, 702), (752, 738), (700, 800), (643, 900)]


def wings(bird, coat):
    bird.lies(LOW, HIGH, lambda p, q: np.interp(p, [0, 0.45, 0.62, 0.8, 1.0], [0, 20e-3, 17.5e-3, 12.0e-3, 6.0e-3]) * (1 - 0.28 * q),
              lambda p, q: 1.5e-3 * step(0.0, 0.25, p) * step(1.05, 0.45, p) * np.sin(np.pi * np.clip(q * 0.86 + 0.10, 0, 1)) ** 0.7 + 0.8e-3)
    rng, plume, about = bird.rng, bird.plume, bird.about
    first = len(bird.sheets)
    # What lies under them, so that nothing shows between two.
    t, v = np.meshgrid(np.linspace(0.02, 0.70, 14), np.linspace(0.04, 0.96, 9), indexing="ij")
    v = 0.96 - (0.96 - v) * (1 - 0.42 * step(0.34, 0.66, t))
    bird.sheet(WINGS, bird.wing(t, v) - bird.wing_out(t, v) * 0.8e-3, bird.wing_out(t, v), DOWN, 0.4, 0.5, np.array(coat.cover) * 0.40, 0.4)
    # The hand's: red along their outer edge, dark beyond it, and gray tips.
    for i in range(9):
        f = i / 8
        plume((0.30 + 0.02 * f, 0.07 + 0.22 * f), (1.0 - 0.17 * f, 0.36 + 0.20 * f), 3.0e-3 + 0.5e-3 * f, VANE, about(coat.edge, 0.07), (-0.3, 0.40 + 0.30 * f), inner=coat.web, tip=about(coat.point, 0.08))
    # The arm's, as red bands one over the other.
    for i in range(7):
        f = i / 6
        plume((0.22, 0.10 + 0.50 * f), (0.72 + 0.09 * f, 0.18 + 0.48 * f), 3.7e-3, VANE, about(np.array(coat.edge) * 1.05, 0.07), (-0.3, 0.85 + 0.22 * f), inner=coat.web, tip=np.array(coat.edge) * 0.5 + np.array(coat.point) * 0.5)
    # The three nearest to the body, broad and dull.
    for i in range(4):
        f = i / 3
        plume((0.26 + 0.04 * f, 0.62 + 0.28 * f), (0.83 - 0.22 * f, 0.72 + 0.20 * f), 4.9e-3, VANE, about(coat.third, 0.06), (-0.2, 1.22 + 0.2 * f), rim=np.array(coat.third) * 0.4 + np.array(coat.point) * 0.9)
    # Rows of covers, the smaller the nearer to the bend of the wing.
    for row, (at, long, half, many) in enumerate([(0.200, 0.220, 3.2, 11), (0.140, 0.180, 2.7, 13), (0.095, 0.150, 2.3, 14), (0.060, 0.130, 2.0, 14), (0.028, 0.110, 1.8, 14), (0.000, 0.095, 1.6, 13)]):
        for i in range(many):
            f = (i + 0.5 * (row % 2) + rng.uniform(-0.12, 0.12)) / many
            p = at + 0.020 * math.sin(math.pi * f)
            tint = np.array(coat.cover) + (np.array(coat.small) - coat.cover) * step(0.35, 0.80, f + 0.10 * row)
            color = about(tint, 0.12)
            plume((max(p, 0.0), 0.03 + 0.95 * f), (p + long * (0.92 + 0.16 * rng.random()), 0.02 + 0.93 * f), half * 1e-3, DOWN, color, (-0.25, 0.95), rim=color * 0.80 + np.array(coat.gray) * (0.26 if row > 1 or f > 0.6 else 0.06))
    # And those of the shoulder, along the back, with gray edges.
    for i in range(54):
        f = (i % 18) / 17
        low = i // 18
        p = 0.05 + 0.42 * f + 0.02 * low
        q = 0.96 - 0.12 * low - 0.04 * (i % 2) + rng.uniform(-0.015, 0.015)
        color = about(coat.back, 0.16)
        plume((p, q), (p + 0.150 + 0.05 * rng.random(), q - 0.01), 2.9e-3 * (0.75 + 0.35 * f), DOWN, color, (-0.1, 1.42 - 0.18 * low), rim=color * 0.62 + np.array(coat.gray) * (0.55 * rng.random()))
    # The breast's feathers go a little over the bend.
    for i in range(26):
        q = 0.02 + 0.56 * (i + rng.uniform(-0.3, 0.3)) / 25
        plume((0.0, q), (0.03 + 0.06 * rng.random(), q - 0.05 + 0.03 * rng.random()), 1.7e-3, DOWN, about(coat.breast, 0.08), (0.1, 1.25))
    bird.mirror(WINGS, first)


# ---- The tail ----

def tail(bird, coat):
    rng = bird.rng
    for i in range(6, 0, -1):
        f = (i - 1) / 5
        long, half = 0.092 * (1 - 0.055 * f * f), 5.6e-3 * (1 - 0.10 * f)
        for side in (1, -1):
            ts, ws = [0.0, 0.10, 0.35, 0.62, 0.82, 0.93, 0.98, 1.0], [0.42, 0.62, 0.86, 1.0, 0.98, 0.80, 0.50, 0.15]
            t, v = np.meshgrid(ts, [-1, -0.88, -0.2, 0, 0.5, 1.0], indexing="ij")
            w = np.interp(t, ts, ws)
            turn = side * (0.010 + 0.040 * f)
            x = 0.012 - t * (long + 0.012)
            y = side * (0.9e-3 + 3.4e-3 * f) - np.sin(turn) * x + v * w * half
            z = 1.6e-3 * (1 - f) - 0.35e-3 * f * f - (v * w) ** 2 * 0.8e-3 - 2.0e-3 * t * t + (0.2e-3 if side > 0 else 0)
            n = np.stack([np.full_like(t, 0.03), 0.22 * v * w, np.ones_like(t)], -1)
            # Red without, duller within and at the end.
            red, dull = bird.about(coat.tail, 0.07), np.array(coat.tail_in)
            tint = np.where((v * side > -0.1)[..., None], red, dull) if i > 1 else red * np.ones((*t.shape, 1))
            tint = tint * (1 - 0.42 * step(0.80, 1.0, t))[..., None]
            bird.sheet(TAIL, np.stack([x, y, z], -1), n, VANE, 0.92, v, tint, t)
    # Covers over its root, above and below.
    for i in range(36):
        up = 1 if i % 2 else -1
        f, back = rng.uniform(-1, 1), rng.uniform(0, 1)
        ts, ws = SOFT
        t, v = np.meshgrid(ts, [-1, -0.5, 0, 0.5, 1.0], indexing="ij")
        w = np.interp(t, ts, ws)
        long, half = rng.uniform(0.018, 0.026), 3.0e-3
        x = 0.016 - 0.019 * back - t * long
        y = f * 4.8e-3 * (1 - 0.30 * t) + v * w * half
        high = (4.4e-3 if up > 0 else 4.8e-3) * (1 - 0.5 * f * f) * (1 - 0.60 * np.clip((0.016 - x) / 0.042, 0, 1)) + 0.25e-3 * back
        z = up * high - 0.4e-3 - 0.3e-3 * up * (v * w) ** 2
        n = np.stack([np.full_like(t, -0.25), f * 0.5 + 0.2 * v, np.full_like(t, float(up))], -1)
        color = bird.about(coat.rump if up > 0 else coat.belly, 0.12)
        if up > 0 and rng.random() < 0.4:
            color = 0.5 * color + 0.5 * np.array(coat.gray)
        bird.sheet(TAIL, np.stack([x, y, z], -1), n, DOWN, 0.85, v, color, t)


def build(out, hen):
    bird = Bird(23, MM, (1130.0, 780.0), math.radians(22), SECTIONS, MARKS, (4.4, 11.0), (1420, 372))
    coat = Coat(bird, hen)
    bird.under(coat, [coat.rump, coat.mask])
    bird.feathers(coat, SIZES, EYE_AT, 3.0e-3)
    bird.eyes(EYE_AT, 3.9e-3, 2.95e-3, [0.012, 0.007, 0.005], [0.115, 0.075, 0.062] if hen else [0.075, 0.030, 0.026], (2.40e-3, 0.50e-3))
    # A cone as deep as it is long, its upper half bent down over the lower.
    bird.bill([(1512, 386), (1545, 386), (1575, 393), (1597, 406), (1609, 427)], [47, 40, 28, 15, 2], [86, 72, 50, 27, 3], 1, coat.bill, coat.gape, rows=19, flat=0.42, fades=0.16)
    bird.bill([(1508, 414), (1540, 412), (1567, 410), (1587, 411), (1600, 415)], [33, 29, 20, 10, 2], [80, 66, 45, 23, 3], -1, np.array(coat.bill) * 0.93, coat.gape, rows=17, flat=0.40, fades=0.16)
    crest(bird, coat)
    wings(bird, coat)
    tail(bird, coat)
    bird.write(out)


for out, hen in zip(sys.argv[sys.argv.index("--") + 1:], (False, True)):
    build(out, hen)
