# Builds data/holo/owl.mesh, the barred owl in Holo Mode's Winter Woods.
#
#   blender -b --factory-startup --python tools/gen-holo-owl.py -- \
#       data/holo/owl.mesh
#
# holo_bird.py says how a bird is built and what the file is like. An owl's
# head is as wide as its neck and its face is a disc of its own, so this lays
# its feathers itself; and what is a crest on others are its eyelids here.

import math
import os
import sys

import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from holo_bird import CREST, DOWN, EYE, EYES, HORN, LONG, SKIN, SOFT, TAIL, VANE, WINGS, Bird, lay, step, through, unit

# Points of a side view of one that sits upright, in pixels. From the rump
# over the back of its head to the middle of its face.
SECTIONS = [
    (384, 672, 440, 712, 38, 0.50),
    (392, 622, 500, 706, 88, 0.50),
    (400, 570, 574, 676, 132, 0.50),
    (410, 520, 634, 626, 158, 0.50),
    (422, 470, 676, 570, 171, 0.50),
    (436, 420, 700, 512, 174, 0.50),
    (451, 370, 710, 454, 168, 0.50),
    (465, 318, 708, 402, 156, 0.50),
    (475, 264, 700, 358, 146, 0.50),
    (483, 210, 692, 332, 142, 0.52),
    (496, 158, 688, 316, 143, 0.52),
    (524, 110, 687, 306, 144, 0.52),
    (566, 77, 688, 299, 142, 0.52),
    (612, 64, 692, 292, 134, 0.52),
    (654, 74, 699, 284, 121, 0.52),
    (687, 100, 707, 266, 99, 0.52),
    (705, 138, 713, 240, 64, 0.52),
    (714, 186, 716, 196, 6, 0.50),
]
SIZES = [17, 19, 22, 24, 23, 18, 14, 12, 10.5, 9.4, 8.9, 8.6, 8.4, 8.2, 7.6, 7, 7, 7]
MM = 0.5e-3
HEAD = (590, 182)
# Of the face, from there, in meters: how far aside and up the eyes are, and
# the middle of the disc and how far it reaches.
EYE_AT = (22.0e-3, -2.0e-3)
DISC = (-5.0e-3, 53.5e-3, 45.5e-3)
LANES = 33
BALL, OPEN = 12.0e-3, 9.8e-3

DARK, BROWN, BUFF = [0.070, 0.040, 0.024], [0.138, 0.082, 0.051], [0.430, 0.325, 0.215]
WHITE, CREAM = [0.720, 0.665, 0.580], [0.720, 0.650, 0.525]


def ribbon(shape, bars, soft=0.009):
    """A feather's outline with a row at each edge of its bars, and how much
    it is in one at each row."""
    ts = sorted({*shape[0], *[max(0.0, min(1.0, e + s)) for a, b in bars for e in (a, b) for s in (-soft, soft)]})
    much = [max([float(np.clip((t - a) / (2 * soft) + 0.5, 0, 1) * np.clip((b - t) / (2 * soft) + 0.5, 0, 1)) for a, b in bars] or [0.0]) for t in ts]
    return (ts, list(np.interp(ts, *shape))), np.array(much)


class Owl(Bird):
    # ---- Its face ----

    def level(self, p):
        """From the middle of the head: ahead, aside and up, the head level."""
        q = p - self.head
        return q[..., 0] * self.co - q[..., 2] * self.si, q[..., 1], q[..., 0] * self.si + q[..., 2] * self.co

    def ahead(self, x, y, z):
        """And back into the body's axes, a way."""
        x, y, z = np.broadcast_arrays(*[np.asarray(v, float) for v in (x, y, z)])
        return np.stack([x * self.co + z * self.si, y, -x * self.si + z * self.co], -1)

    def skin(self, u, a):
        p = super().skin(u, a)
        if not hasattr(self, "coarse") or not hasattr(self, "head"):
            return p
        x, y, z = self.level(p)
        front = step(12e-3, 36e-3, x)
        far = np.hypot(np.abs(y) - EYE_AT[0], z - EYE_AT[1])
        # Hollow about each eye, with a ridge from the brow to the bill.
        push = front * (-4.2e-3 * np.exp(-(far / 15e-3) ** 2) + 3.4e-3 * np.exp(-(y / 7e-3) ** 2) * step(-34e-3, -18e-3, z) * step(34e-3, 12e-3, z))
        return p + self.ahead(push, 0 * push, 0 * push)

    def disc(self, x, y, z):
        """How far out on the disc of its face a place is, 1 at its rim."""
        up = z - DISC[0]
        high = DISC[2] * np.where(up > 0, 1 - 0.17 * np.exp(-(y / 10e-3) ** 2), 1.0)
        least = np.where(up > 0, 0.0, 34e-3 * np.clip(-up / DISC[2], 0, 1) ** 2)
        return np.where(x > least, np.hypot(y / DISC[1], up / high), 9.0)

    def face(self, y, z, luck):
        """What color the disc is there."""
        side, up = np.abs(y), z - DISC[0]
        d = np.hypot(side - EYE_AT[0], z - EYE_AT[1])
        out = self.disc(0.05, y, z)
        n = len(y)
        # Gray, with darker rings about each eye.
        ring = 0.5 + 0.5 * np.cos((d + 0.8e-3 * (luck - 0.5)) / 5.4e-3 * 2 * np.pi)
        c = lay(np.repeat([[0.475, 0.430, 0.375]], n, 0), [[0.140, 0.112, 0.090]], (0.12 + 0.78 * ring) * step(10e-3, 14e-3, d) * step(1.05, 0.72, out))
        # White brows that meet over the bill, and white beside and under it.
        brow = np.exp(-((side - 5.5e-3 - 0.30 * np.maximum(z, 0)) / 4.6e-3) ** 2) * step(-6e-3, 0e-3, z) * step(26e-3, 12e-3, z)
        lore = np.exp(-((side - 8e-3) / 7.0e-3) ** 2) * step(-4e-3, -11e-3, z) * step(-46e-3, -30e-3, z)
        c = lay(c, [[0.700, 0.655, 0.590]], np.maximum(brow, lore) * (0.72 + 0.28 * luck))
        chin = step(0.50, 0.78, out) * step(-0.42, -0.80, up / np.maximum(np.hypot(y, up), 1e-6))
        c = lay(c, [WHITE], chin * (0.75 + 0.25 * luck))
        c = lay(c, [[0.060, 0.042, 0.032]], step(12.4e-3, 10.2e-3, d) * 0.80)
        # From the crown a dark line comes down between the eyes.
        c = lay(c, [DARK], step(4.0e-3, 2.4e-3, side - 0.11 * np.maximum(z - 8e-3, 0)) * step(5e-3, 11e-3, z) * 0.92)
        # Its rim, of short dark feathers with white dots.
        rim = step(0.88, 0.94, out + 0.05 * (luck - 0.5)) * (1 - 0.85 * chin)
        c = lay(c, [DARK], rim)
        return lay(c, [WHITE], rim * (luck > 0.80) * 0.8) * (0.86 + 0.28 * luck)[:, None]

    def paint(self, u, a, p, luck):
        """The color of a feather there, the other one it has, and how."""
        luck = np.asarray(luck, float)
        c, n = np.cos(a), len(u)
        x, y, z = self.level(p)
        on_face = self.disc(x, y, z) < 1.0
        own = np.full(n, 0.0)
        # Its back: brown, with white and buff ends.
        base = np.repeat([BROWN], n, 0) * (0.80 + 0.40 * luck)[:, None]
        other = lay(np.repeat([WHITE], n, 0), [BUFF], (self.rng.random(n) < 0.45) * 0.8)
        own[:] = np.where(self.rng.random(n) < 0.62, 90, 0)
        # No two of those that make bars are quite as pale, or as broad.
        some = self.rng.random(n)
        # Crown and nape are barred across by their ends.
        head = u > 6.6
        base[head] = (np.array([0.128, 0.079, 0.051]) * (0.80 + 0.40 * luck)[:, None])[head]
        other[head] = lay(np.array([[0.560, 0.485, 0.385]]) * (0.55 + 0.50 * some)[:, None], [WHITE], step(1.22, 1.04, self.disc(x, y, z)) * 0.9)[head]
        own[head] = (85 + 5 * some)[head]
        # Across its throat and breast, white ends on brown.
        ruff = (c < 0.25) & (u > 5.15 + 0.5 * (luck - 0.5)) & ~on_face
        ruff &= (u < 10.5)
        base[ruff] = (np.array([0.205, 0.132, 0.087]) * (0.80 + 0.40 * luck)[:, None])[ruff]
        other[ruff] = lay(np.array([[0.700, 0.640, 0.550]]) * (0.72 + 0.36 * luck)[:, None], [BUFF], 0.45 * (some < 0.35))[ruff]
        own[ruff] = (np.where(u > 7.0, 74, 77) + 9 * some * some)[ruff]
        # Its chin is white.
        chin = step(-74e-3, -52e-3, z) * step(20e-3, 36e-3, x)
        base = lay(base, [[0.520, 0.455, 0.375]], np.where(ruff, chin, 0.0))
        # Below that cream, and streaks down it that one feather hands on to
        # the next.
        belly = (c < 0.10) & (u <= 5.15 + 0.5 * (luck - 0.5))
        base[belly] = (np.array(CREAM) * (0.88 + 0.22 * luck)[:, None])[belly]
        lane = np.abs((a / (2 * np.pi) * LANES) % 1.0 - 0.5)
        streak = belly & (lane < 0.13) & (u > 1.7)
        other[streak] = np.array([0.150, 0.086, 0.050])
        own[belly] = 0
        own[streak] = 101
        other[streak] *= (0.8 + 0.5 * luck)[streak][:, None]
        if on_face.any():
            base[on_face] = self.face(y, z, luck)[on_face]
            own[on_face] = 0
        return base, other, own.astype(int)

    def feathers(self):
        """Over all but its face, in rows from there back. The rows run
        together at its chin, so there only some of them have a feather."""
        rng, last = self.rng, self.last
        us, angles = np.linspace(0, last, 260), np.linspace(0, 2 * np.pi, 97)
        grid = self.skin(us[:, None], angles[None])
        arc = np.concatenate([np.zeros((1, 97)), np.cumsum(np.linalg.norm(np.diff(grid, axis=0), axis=2), 0)])
        far = lambda u, k: np.interp(u, us, arc[:, k])
        since = np.full(97, 1e9)
        u, odd = last - 1.0, 0
        while u > 0.10:
            size = float(np.interp(u, range(last + 1), SIZES)) * 1e-3
            ring = self.skin(np.full(97, u), angles)
            slim = 0.72 if u < 5.3 else 1.0
            many = max(int(np.linalg.norm(np.diff(ring, axis=0), axis=1).sum() / (size * 0.50 * slim)), 7)
            a = (np.arange(many) + 0.5 * odd + rng.uniform(-0.22, 0.22, many)) / many * 2 * np.pi
            if u < 5.3:
                # Down the belly every other one stands in line for a streak.
                lane = (np.round(a / (2 * np.pi) * LANES - 0.5) + 0.5) / LANES * 2 * np.pi
                a = np.where(rng.random(many) < 0.6, lane + rng.normal(0, 0.012, many), a)
            here = np.clip(u + rng.uniform(-0.5, 0.5, many) * 0.075, 0.05, last - 0.02)
            k = np.round(a / (2 * np.pi) * 96).astype(int) % 97
            now = np.array([far(u, i) for i in range(97)])
            takes = since - now > 0.36 * size
            root, out = self.skin(here, a), self.out_of(here, a)
            # Those that make bars are all of one length.
            even = (u > 5.3) & ((np.cos(a) < 0.25) | (u > 6.6))
            long = np.minimum(size * np.where(even, rng.uniform(1.36, 1.56, many), rng.uniform(1.25, 1.65, many)), 38e-3)
            at = np.array([far(h, i) for h, i in zip(here, k)])
            back = lambda much: np.array([np.interp(max(d - m, 0.0), arc[:, i], us) for d, m, i in zip(at, much, k)])
            tip, near = back(long), back(0.85 * long)
            way = unit(self.skin(near, a + rng.uniform(-0.03, 0.03, many)) - root + 1e-9)
            way = unit(way + np.array([-1.0, 0, 0]) * step(1.2, 0.3, here)[:, None])
            # Where the skin is hollow, as under its chin, their ends must rise.
            sinks = np.sum((root + way * long[:, None] - self.skin(tip, a)) * self.out_of(tip, a), axis=1)
            lifts = np.clip((0.07 * size - sinks) / long, 0.012, 0.40) + 0.020 * rng.random(many)
            luck = rng.random(many)
            color, other, own = self.paint(here, a, root + way * long[:, None] * 0.5, luck)
            keep = takes[k] & (self.disc(*self.level(root + way * long[:, None] * 0.15)) > 1.0)
            for i in np.flatnonzero(keep):
                wide = 0.50 if 0 < own[i] < 100 else 0.38 * slim if np.cos(a[i]) < 0.1 else 0.38
                self.quills.append((root[i], way[i], out[i], long[i], size * wide * rng.uniform(0.92, 1.08), float(lifts[i]), 0.90 + 0.10 * rng.random(), color[i], self.bends(here[i]), self.bends(tip[i]), other[i], int(own[i])))
            since = np.where(takes, now, since)
            speed = np.max(np.linalg.norm(self.skin(u, angles) - self.skin(u - 0.05, angles), axis=1)) / 0.05
            u -= size * 0.42 / max(speed, 2e-3)
            odd ^= 1

    def in_front(self, y, z):
        """The skin of its face there, and the way out of it."""
        o, d = self.head + self.ahead(0.2, y, z), self.ahead(-1.0, 0.0, 0.0)
        hit = self.tree.ray_cast(Vector(o), Vector(d))
        if hit[0] is None:
            return None
        n = np.array(hit[1])
        return np.array(hit[0]), n if n @ d < 0 else -n

    def disc_feathers(self):
        """Its face: fine feathers that go out from each eye."""
        rng = self.rng
        gap = 1.75e-3
        for i in range(int(2 * 0.056 / gap)):
            for j in range(int(2 * 0.050 / gap)):
                y, z = -0.056 + gap * (i + 0.5 * (j % 2) + rng.uniform(-0.4, 0.4)), DISC[0] - 0.050 + gap * (j + rng.uniform(-0.4, 0.4))
                side, sign = abs(y), 1.0 if y > 0 else -1.0
                d = math.hypot(side - EYE_AT[0], z - EYE_AT[1])
                hit = self.in_front(y, z)
                if hit is None or d < OPEN + 0.6e-3:
                    continue
                p, n = hit
                x, _, _ = self.level(p)
                if self.disc(x, np.array(y), np.array(z)) > 1.02:
                    continue
                to = np.array([side - 0.72 * EYE_AT[0], z - EYE_AT[1] + 2e-3])
                to = to / max(np.linalg.norm(to), 1e-6)
                # Over the bill they go up and apart, and beside it down.
                mid = float(step(12e-3, 5e-3, side))
                to = to * (1 - mid) + mid * (np.array([0.35, 1.0]) if z > -15e-3 else np.array([0.55, -1.0]))
                to = to + rng.normal(0, 0.16, 2)
                way = self.ahead(0.0, sign * to[0], to[1])
                way = unit(way - n * (way @ n))
                long = 7.0e-3 * rng.uniform(0.8, 1.35) * (0.72 if d < 13e-3 else 1.0)
                q = p + way * long * 0.75
                _, qy, qz = self.level(q)
                luck = np.array([rng.random()])
                color = self.face(np.array([qy]), np.array([qz]), luck)[0]
                self.quills.append((p, way, n, long, rng.uniform(0.95e-3, 1.45e-3), 0.05 + 0.07 * rng.random(), 0.92 + 0.08 * rng.random(), color, 1.0, 1.0))

    def its_eyes(self):
        """Both look ahead. Each has a dark rim, and a lid that turns down
        over it."""
        first = len(self.sheets)
        p, _ = self.in_front(*EYE_AT)
        turn = math.radians(17)
        look = self.ahead(math.cos(turn), math.sin(turn), 0.0)
        deep = math.sqrt(BALL ** 2 - OPEN ** 2)
        self.eye = p - look * (deep + 0.2e-3)
        e1 = unit(np.cross(look, self.ahead(0, 0, 1.0)))
        e2 = np.cross(e1, look)
        t, a = np.meshgrid(np.linspace(0, 1.10, 12), np.linspace(0, 2 * np.pi, 33), indexing="ij")
        n = np.cos(t)[..., None] * look + np.sin(t)[..., None] * (np.cos(a)[..., None] * e1 + np.sin(a)[..., None] * e2)
        # Nearly black, with a little brown about the pupil.
        color = np.array([0.0035, 0.0028, 0.0026]) + np.array([0.012, 0.006, 0.003]) * (step(0.45, 0.60, t) * step(0.95, 0.75, t))[..., None]
        self.sheet(EYES, self.eye + n * BALL, n, EYE, 0.9, 0.0, color, 0.0)
        t, a = np.meshgrid(np.linspace(0, 1, 7), np.linspace(0, 2 * np.pi, 41), indexing="ij")
        half = OPEN - 0.5e-3 + 3.0e-3 * t
        round_ = np.cos(a)[..., None] * e1 + np.sin(a)[..., None] * e2
        rise = 0.5e-3 + 0.9e-3 * np.sin(np.pi * np.clip(t * 1.1, 0, 1)) - 1.7e-3 * t
        q = self.eye + look * deep + rise[..., None] * look + half[..., None] * round_
        self.sheet(EYES, q, look + (t * 1.1 - 0.4)[..., None] * round_, HORN, 0.75, 0.0, [0.030, 0.021, 0.017], 0.2)
        self.mirror(EYES, first)
        # The lids are pale, and feathered but for their edge. They turn about
        # one line through both eyes.
        first = len(self.sheets)
        up, side = np.meshgrid(np.radians(np.linspace(44, 160, 12)), np.radians(np.linspace(-64, 64, 13)) + turn, indexing="ij")
        n = self.ahead(np.cos(side) * np.cos(up), np.sin(side), np.cos(side) * np.sin(up))
        edge = step(math.radians(52), math.radians(46), up)[..., None]
        self.sheet(CREST, self.eye + n * (BALL + 0.35e-3), n, DOWN, 0.8, 0.5, np.array([0.240, 0.205, 0.170]) * (1 - edge) + np.array([0.030, 0.021, 0.017]) * edge, 0.6)
        self.mirror(CREST, first)
        print("EYES from the head", [round(float(v), 5) for v in self.level(self.eye)])


# ---- The folded wings ----

LOW = [(612, 424), (622, 500), (606, 575), (574, 636), (534, 690), (490, 738), (442, 784), (398, 824), (355, 860), (316, 886)]
HIGH = [(572, 352), (522, 350), (484, 382), (458, 432), (440, 492), (424, 556), (406, 622), (382, 696), (346, 776), (306, 876)]


def wings(owl):
    owl.lies(LOW, HIGH, lambda p, q: np.interp(p, [0, 0.35, 0.50, 0.62, 0.78, 1.0], [0, 0, 62e-3, 54e-3, 36e-3, 14e-3]) * (1 - 0.42 * q),
             lambda p, q: 5.5e-3 * step(0.0, 0.22, p) * step(1.05, 0.45, p) * np.sin(np.pi * np.clip(q * 0.86 + 0.10, 0, 1)) ** 0.7 + 2.0e-3
             - step(0.62, 0.42, p) * (5.0e-3 * step(0.84, 1.0, q) + 3.0e-3 * step(0.14, 0.0, q)))
    rng, about = owl.rng, owl.about
    first = len(owl.sheets)
    t, v = np.meshgrid(np.linspace(0.02, 0.72, 16), np.linspace(0.04, 0.96, 10), indexing="ij")
    v = 0.96 - (0.96 - v) * (1 - 0.42 * step(0.34, 0.66, t))
    owl.sheet(WINGS, owl.wing(t, v) - owl.wing_out(t, v) * 2.4e-3, owl.wing_out(t, v), DOWN, 0.4, 0.5, np.array(DARK) * 0.7, 0.4)

    def long_one(from_, to, half, bars, pale, lift, dark):
        """One it flies with, with pale bars across that are whiter without."""
        shape, much = ribbon(LONG, bars)
        base = about(dark, 0.08)
        v = np.array([-1, -0.88, -0.45, 0, 0.5, 1.0])
        tint = base + (np.array(pale) - base) * (much[:, None] * np.interp(v, [-1, -0.45, 0.2, 1], [1.0, 1.0, 0.80, 0.55]))[..., None]
        # They wear pale at their very ends.
        tint = tint + (np.array(BUFF) - tint) * (0.55 * step(0.955, 0.995, np.array(shape[0])))[:, None, None]
        owl.plume(from_, to, half, VANE, tint, lift, shape=shape)

    def cover(from_, to, half, over, spot, dark, pale, wide=0.30):
        """A small one, with a spot at its end on the side that is seen."""
        ts = [0.0, 0.30, 0.56, 0.81, 0.85, 0.94, 0.97, 1.0]
        ws = np.interp(ts, SOFT[0], SOFT[1])
        ws[-3:] = [0.66, 0.42, 0.16]
        base = about(dark, 0.16)
        tint = np.repeat(np.repeat(base[None, None], 8, 0), 6, 1)
        if spot > 0:
            on = np.array([0, 0, 0, 0, 1, 1, 0.45, 0.1])[:, None] * np.interp([-1, -0.88, -0.45, 0, 0.5, 1.0], [-1, wide - 0.45, wide], [1, 1, 0])[None]
            tint = tint + (about(pale, 0.06) - tint) * (on * spot)[..., None]
        owl.plume(from_, to, half, DOWN, tint, over, shape=(ts, ws))

    many = lambda n, off, wide=0.036, gap=0.112: [(off + gap * i, off + gap * i + wide) for i in range(n)]
    for i in range(9):
        f = i / 8
        long_one((0.28 + 0.02 * f, 0.07 + 0.20 * f), (1.0 - 0.19 * f, 0.40 + 0.18 * f), 11.5e-3 + 1.5e-3 * f, many(7, 0.30 + 0.012 * (i % 3)), [0.500, 0.405, 0.290], (-1.0, 1.2 + 0.9 * f), DARK)
    for i in range(8):
        f = i / 7
        long_one((0.22, 0.10 + 0.48 * f), (0.74 + 0.07 * f, 0.16 + 0.50 * f), 14.0e-3, many(6, 0.40 + 0.012 * (i % 2), 0.045, 0.125), [0.560, 0.470, 0.350], (-1.0, 2.8 + 0.7 * f), [0.085, 0.050, 0.030])
    for i in range(5):
        f = i / 4
        long_one((0.24 + 0.05 * f, 0.62 + 0.28 * f), (0.84 - 0.16 * f, 0.70 + 0.22 * f), 16.5e-3, many(6, 0.36, 0.05, 0.125), [0.470, 0.370, 0.260], (-0.6, 4.0 + 0.6 * f), [0.098, 0.058, 0.035])
    # Rows of covers, the smaller the nearer to the bend of the wing.
    rows = [(0.235, 0.230, 11.5, 11, 0.97), (0.165, 0.195, 9.8, 12, 0.85), (0.115, 0.165, 8.4, 13, 0.75), (0.075, 0.140, 7.2, 13, 0.60), (0.040, 0.120, 6.2, 13, 0.50), (0.010, 0.105, 5.4, 12, 0.40)]
    for row, (at, long, half, n, often) in enumerate(rows):
        for i in range(n):
            f = (i + 0.5 * (row % 2) + rng.uniform(-0.12, 0.12)) / n
            p = at + 0.020 * math.sin(math.pi * f)
            spot = float(rng.random() < often)
            cover((max(p, 0.0), 0.03 + 0.95 * f), (p + long * (0.92 + 0.16 * rng.random()), 0.02 + 0.93 * f), half * 1e-3, (-0.8, 3.0), spot * (0.75 + 0.25 * rng.random()), BROWN if row < 3 else [0.098, 0.056, 0.034], WHITE if rng.random() < 0.75 else BUFF, 0.20 if row < 2 else 0.05)
    # And those of the shoulder, along the back, with the largest spots.
    for i in range(48):
        f, low = (i % 16) / 15, i // 16
        p = 0.05 + 0.42 * f + 0.02 * low
        q = 0.96 - 0.12 * low - 0.04 * (i % 2) + rng.uniform(-0.015, 0.015)
        cover((p, q), (p + 0.165 + 0.05 * rng.random(), q - 0.01), 10.5e-3 * (0.75 + 0.35 * f), (-0.3, 4.6 - 0.6 * low), 1.0 if low == 2 else 0.7 * (rng.random() < 0.8), BROWN, WHITE if low == 2 else BUFF, 0.45 if low == 2 else 0.25)
    # The breast's feathers go a little over the bend.
    for i in range(30):
        q = 0.02 + 0.70 * (i + rng.uniform(-0.3, 0.3)) / 29
        cover((0.0, q), (0.05 + 0.06 * rng.random(), q - 0.05 + 0.03 * rng.random()), 5.6e-3, (0.4, 4.0), 0.75, [0.150, 0.092, 0.058], WHITE, 0.3)
    owl.mirror(WINGS, first)


# ---- The tail ----

def tail(owl):
    rng = owl.rng
    for i in range(6, 0, -1):
        f = (i - 1) / 5
        long, half = 0.176 * (1 - 0.075 * f * f), 17.0e-3 * (1 - 0.10 * f)
        for side in (1, -1):
            outline = ([0.0, 0.10, 0.35, 0.62, 0.82, 0.93, 0.98, 1.0], [0.42, 0.62, 0.86, 1.0, 0.97, 0.78, 0.48, 0.14])
            off = 0.13 + 0.012 * (i % 2)
            (ts, ws), much = ribbon(outline, [(off + 0.152 * k, off + 0.152 * k + 0.048) for k in range(6)], 0.007)
            t, v = np.meshgrid(ts, [-1, -0.88, -0.2, 0, 0.5, 1.0], indexing="ij")
            w = np.interp(t, ts, ws)
            turn = side * (0.012 + 0.050 * f)
            x = 0.036 - t * (long + 0.036)
            y = side * (2.4e-3 + 13.0e-3 * f) - np.sin(turn) * x + v * w * half
            z = 5.0e-3 * (1 - f) - 1.1e-3 * f * f - (v * w) ** 2 * 2.2e-3 - 6.0e-3 * t * t + (0.6e-3 if side > 0 else 0)
            n = np.stack([np.full_like(t, 0.03), 0.22 * v * w, np.ones_like(t)], -1)
            base = owl.about([0.092, 0.056, 0.035], 0.08)
            tint = base + (np.array([0.470, 0.355, 0.235]) - base) * (much[:, None] * np.interp(v[0] * side, [-1, 0.2, 1], [0.75, 0.9, 1.0]))[..., None]
            tint = tint + (np.array([0.520, 0.430, 0.320]) - tint) * (0.8 * step(0.955, 0.985, t))[..., None]
            owl.sheet(TAIL, np.stack([x, y, z], -1), n, VANE, 0.92, v, tint, t)
    # Covers over its root, brown above and cream below.
    for i in range(44):
        up = 1 if i % 2 else -1
        f, back = rng.uniform(-1, 1), rng.uniform(0, 1)
        ts, ws = SOFT
        t, v = np.meshgrid(ts, [-1, -0.5, 0, 0.5, 1.0], indexing="ij")
        w = np.interp(t, ts, ws)
        long, half = rng.uniform(0.050, 0.075) * (1.25 if up < 0 else 1.0), 9.0e-3
        x = 0.046 - 0.050 * back - t * long
        y = f * 17e-3 * (1 - 0.25 * t) + v * w * half
        high = 14.5e-3 * (1 - 0.5 * f * f) * (1 - 0.62 * np.clip((0.046 - x) / 0.125, 0, 1)) + 0.8e-3 * back
        z = up * high - 1.4e-3 - 1.0e-3 * up * (v * w) ** 2
        n = np.stack([np.full_like(t, -0.25), f * 0.5 + 0.2 * v, np.full_like(t, float(up))], -1)
        color = owl.about(BROWN if up > 0 else CREAM, 0.12) * np.ones((*t.shape, 1))
        if up > 0:
            color = color + (np.array(BUFF) - color) * step(0.80, 0.95, t)[..., None]
        owl.sheet(TAIL, np.stack([x, y, z], -1), n, DOWN, 0.85, v, color, t)


def build(out):
    owl = Owl(31, MM, (555.0, 480.0), math.radians(62), SECTIONS, [], (4.6, 9.6), HEAD, coarse=3.0)
    owl.under(lambda u, a, p, luck: owl.paint(u, a, p, luck)[0], [CREAM, [0.3, 0.26, 0.21]], rings=96, sides=56)
    owl.feathers()
    owl.disc_feathers()
    owl.its_eyes()
    yellow, root = [0.690, 0.390, 0.050], [0.420, 0.300, 0.110]
    owl.bill([(700, 220), (717, 225), (727, 237), (729, 253), (723, 270)], [12, 12, 10, 6.5, 1.2], [27, 25, 19, 11, 2], 1, yellow, root, rows=19, flat=0.75, fades=0.22)
    owl.bill([(698, 240), (710, 246), (718, 255)], [7, 6, 2], [20, 14, 3], -1, np.array(yellow) * 0.85, root, rows=9, flat=0.6, fades=0.2)
    wings(owl)
    tail(owl)
    owl.write(out)


build(sys.argv[sys.argv.index("--") + 1])
