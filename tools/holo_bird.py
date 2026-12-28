# What the birds of Holo Mode's Winter Woods have in common while Blender
# builds them: gen-holo-dove.py, gen-holo-cardinal.py and gen-holo-owl.py say
# what each is like.
#
# A bird is one skin from the bill to the rump, drawn through sections that
# were measured on real birds, with its feathers laid over it from the bill
# back. The app bends that skin along the neck. Wings, tail and crest are laid
# out feather by feather and stay stiff.
#
# The file, all little-endian: "BIRD", how far its back is raised as it was
# built, how many times coarser it is measured than below, then the joints as
# f32 (where the neck leaves the body and its way
# there, where it comes to the head and its way there in the head's own axes,
# and the head's place), then two lists, each with its count as u32 before it:
#   sheets  part u8, rows u8, across u8, 0, then a point each:
#           place 3 i16 (200000 to the meter), way out 3 i8, kind u8,
#           open u8, side i8, color 3 u8 (square roots), along u8, bend u8
#   quills  place 3 i16, way 3 i8, out 3 i8, long, half width (50 um), lift
#           (1/255), open u8, color 3 u8, bend at its root and at its tip u8,
#           another color 3 u8, and how it has that u8: 0 not at all, up to 100
#           from so many hundredths of its length to its tip, 101 along its
#           middle
# Sheets are grids. Places are in the axes of the part they belong to: 0 the
# skin, 1 the folded wings, 2 the tail, 3 the eyes, 4 the crest.

import math
import struct

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

DOWN, VANE, HORN, EYE = 20, 21, 22, 23
SKIN, WINGS, TAIL, EYES, CREST = 0, 1, 2, 3, 4

# How wide a feather is along it, a soft one and one it flies with.
SOFT = ([0.0, 0.25, 0.50, 0.74, 0.90, 1.0], [0.55, 0.92, 1.0, 0.90, 0.62, 0.14])
LONG = ([0.0, 0.16, 0.34, 0.52, 0.70, 0.85, 0.95, 1.0], [0.45, 0.85, 1.0, 1.0, 0.93, 0.74, 0.44, 0.08])


def step(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def lay(base, over, much):
    """One color over another."""
    return base + (over - base) * np.asarray(much)[:, None]


def col(*v):
    return np.array(v)[None]


def through(keys, x):
    """A smooth curve through points that are one apart."""
    keys = np.asarray(keys, float)
    n = len(keys)
    x = np.clip(np.asarray(x, float), 0, n - 1)
    i = np.minimum(x.astype(int), n - 2)
    f = (x - i)[..., None] if keys.ndim > 1 else x - i
    get = lambda k: keys[np.clip(k, 0, n - 1)]
    a, b, c, d = get(i - 1), get(i), get(i + 1), get(i + 2)
    a = np.where((i == 0)[..., None] if keys.ndim > 1 else i == 0, 2 * b - c, a)
    d = np.where((i == n - 2)[..., None] if keys.ndim > 1 else i == n - 2, 2 * c - b, d)
    return b + 0.5 * f * (c - a + f * (2 * a - 5 * b + 4 * c - d + f * (3 * (b - c) + d - a)))


def bow(a, da, b, db, t):
    """As plumed.rs has it."""
    pull = 0.9 * np.linalg.norm(b - a) + 0.006
    t = np.asarray(t, float)[..., None]
    t2, t3 = t * t, t * t * t
    return (2 * t3 - 3 * t2 + 1) * a + (t3 - 2 * t2 + t) * pull * da + (3 * t2 - 2 * t3) * b + (t3 - t2) * pull * db


class Bird:
    """`mm` is a pixel of the side view in meters, `mid` its middle there and
    `leans` how far its back is raised. A section is its upper and lower end
    in that view, half its width in pixels, and how far down it is widest;
    `marks` are swellings of the skin: where, how wide and how high in mm.
    From one section to another it bends along a bow, the rest is stiff. A
    large one is measured more coarsely in the file."""

    def __init__(self, seed, mm, mid, leans, sections, marks, bends, head, coarse=1.0):
        self.rng = np.random.default_rng(seed)
        self.mm, self.mid, self.leans, self.coarse = mm, mid, leans, coarse
        self.co, self.si = math.cos(leans), math.sin(leans)
        self.sect, self.last, self.marks = np.array(sections, float), len(sections) - 1, marks
        self.sheets, self.quills = [], []
        self.head = self.seen(*head)
        a, b = bends
        self.a, self.b = self.middle(a), self.middle(b)
        self.da, self.db = unit(self.middle(a + 0.5) - self.middle(a - 0.2)), unit(self.middle(b + 0.3) - self.middle(b - 0.6))
        t = np.linspace(0, 1, 400)
        line = bow(self.a, self.da, self.b, self.db, t)
        self.us = np.linspace(a, b, 200)
        s = t[np.argmin(np.linalg.norm(self.middle(self.us)[:, None] - line[None], axis=2), axis=1)]
        s = np.maximum.accumulate(s)
        # It sets in softly: the breast is wide, and would fold.
        self.ss = ((s - s[0]) / (s[-1] - s[0])) ** 1.35

    def seen(self, x, y):
        """From the side view into the body's own axes: ahead, left, up."""
        a, b = (np.asarray(x, float) - self.mid[0]) * self.mm, (self.mid[1] - np.asarray(y, float)) * self.mm
        return np.stack([a * self.co + b * self.si, np.zeros_like(a), -a * self.si + b * self.co], -1)

    # ---- The skin ----

    def skin(self, u, a):
        """The skin at a section and an angle from its back, to the left."""
        u, a = np.broadcast_arrays(np.asarray(u, float), np.asarray(a, float))
        k = through(self.sect, u)
        top, low = self.seen(k[..., 0], k[..., 1]), self.seen(k[..., 2], k[..., 3])
        s, c = np.sin(a), np.cos(a)
        # A little fuller than an ellipse.
        full = 2.0 / (2.0 + 0.16 * step(1.0, 4.0, u))
        s, c = np.sign(s) * np.abs(s) ** full, np.sign(c) * np.abs(c) ** full
        f = k[..., 5:6]
        mid = top + (low - top) * f
        p = np.where(c[..., None] > 0, mid + (top - mid) * c[..., None], mid - (low - mid) * c[..., None])
        p[..., 1] = k[..., 4] * self.mm * s
        side = step(0.25, 0.75, np.abs(s))
        for at, wide, much in self.marks:
            far = p - self.seen(*at)
            far = np.hypot(far[..., 0], far[..., 2]) / (wide * 1e-3)
            p[..., 1] += np.sign(s) * side * much * 1e-3 * np.exp(-far * far)
        return p

    def out_of(self, u, a):
        """The way out of the skin there."""
        u = np.clip(u, 0.06, self.last - 0.06)
        along, round_ = self.skin(u + 0.03, a) - self.skin(u - 0.03, a), self.skin(u, a + 0.02) - self.skin(u, a - 0.02)
        return unit(np.cross(along, round_))

    def middle(self, u):
        k = through(self.sect, u)
        return self.seen(k[..., 0] + (k[..., 2] - k[..., 0]) * 0.46, k[..., 1] + (k[..., 3] - k[..., 1]) * 0.46)

    def bends(self, u):
        return np.interp(u, self.us, self.ss)

    # ---- What the file is made of ----

    def sheet(self, part, p, n, kind, open_, side, color, along, bend=0.0):
        rows, across = p.shape[:2]
        full = lambda v, k=None: np.broadcast_to(np.asarray(v, float), (rows, across) if k is None else (rows, across, k)).copy()
        self.sheets.append((part, p, unit(n), kind, full(open_), full(side), full(color, 3), full(along), full(bend)))

    def mirror(self, part, first):
        for q in self.sheets[first:]:
            if q[0] == part:
                self.sheets.append((part, q[1][:, ::-1] * [1, -1, 1], q[2][:, ::-1] * [1, -1, 1], *[v if np.isscalar(v) else v[:, ::-1] for v in q[3:]]))

    def about(self, color, much=0.10):
        return np.array(color) * self.rng.uniform(1 - much, 1 + much)

    def under(self, paint, ends, rings=84, sides=40):
        """What is seen between the feathers, shut at both ends."""
        gu, ga = np.meshgrid(np.linspace(0, self.last, rings) ** 1.0, np.linspace(0, 2 * np.pi, sides + 1), indexing="ij")
        gp, gn = self.skin(gu, ga), self.out_of(gu, ga)
        gc = paint(gu.ravel(), ga.ravel(), gp.reshape(-1, 3), np.full(gu.size, 0.45)).reshape(rings, sides + 1, 3)
        self.sheet(SKIN, gp - gn * 0.35e-3, gn, DOWN, 0.75, 0.5, gc * 0.82, 0.55, self.bends(gu))
        for at, sign, color in ((0, -1, ends[0]), (self.last, 1, ends[1])):
            ring = self.skin(np.full(sides + 1, at), np.linspace(0, 2 * np.pi, sides + 1))
            mid = ring[:-1].mean(0)
            p = np.stack([ring, np.repeat(mid[None], sides + 1, 0)][::-sign])
            self.sheet(SKIN, p, np.broadcast_to([sign * self.co, 0, 0.0], p.shape), DOWN, 0.6, 0.5, color, 0.5, 1.0 if at else 0.0)
        self.ground, self.out = gp, gn
        faces = [(i * (sides + 1) + j, i * (sides + 1) + j + 1, (i + 1) * (sides + 1) + j + 1, (i + 1) * (sides + 1) + j) for i in range(rings - 1) for j in range(sides)]
        self.tree = BVHTree.FromPolygons([Vector(p) for p in gp.reshape(-1, 3)], faces)

    def feathers(self, paint, sizes, eye, clear):
        """Over all of it, in rows from the bill back; none over the eye."""
        rng, last, skin = self.rng, self.last, self.skin
        u, odd = last - 0.10, 0
        eye = self.seen(*eye)
        while u > 0.10:
            size = float(np.interp(u, range(last + 1), sizes)) * 1e-3
            ring = skin(np.full(65, u), np.linspace(0, 2 * np.pi, 65))
            many = max(int(np.linalg.norm(np.diff(ring, axis=0), axis=1).sum() / (size * 0.47)), 7)
            a = (np.arange(many) + 0.5 * odd + rng.uniform(-0.22, 0.22, many)) / many * 2 * np.pi
            here = np.clip(u + rng.uniform(-0.5, 0.5, many) * 0.10 * min(1, size / 5e-3), 0.05, last - 0.02)
            root, out = skin(here, a), self.out_of(here, a)
            speed = np.linalg.norm(skin(here - 0.05, a) - root, axis=1) / 0.05
            long = size * rng.uniform(1.15, 1.70, many)
            tip = np.maximum(here - long / np.maximum(speed, 1e-4), 0.0)
            near = np.maximum(here - 0.5 * long / np.maximum(speed, 1e-4), 0.0)
            way = unit(skin(near, a + rng.uniform(-0.04, 0.04, many)) - root + 1e-9)
            # Those at the rump go on over the roots of the tail.
            way = unit(way + np.array([-1.0, 0, 0]) * step(1.2, 0.3, here)[:, None])
            luck = rng.random(many)
            color = paint(here, a, root + way * long[:, None] * 0.5, luck)
            far = np.linalg.norm((root + way * long[:, None] * 0.4 - eye)[:, [0, 2]], axis=1)
            keep = ~((far < clear) & (np.abs(root[:, 1]) > 3e-3))
            for i in np.flatnonzero(keep):
                self.quills.append((root[i], way[i], out[i], long[i], size * rng.uniform(0.33, 0.42), 0.015 + 0.022 * rng.random(), 0.90 + 0.10 * rng.random(), color[i], self.bends(here[i]), self.bends(tip[i])))
            ds = np.linalg.norm(np.diff(skin(np.array([u, u - 0.05]), 1.2), axis=0)) / 0.05
            u -= size * 0.42 / max(ds, 2e-3)
            odd ^= 1

    def side_at(self, p):
        """How far to the left the skin is, or nothing where there is none."""
        hit = self.tree.ray_cast(Vector((p[0], 0.2, p[2])), Vector((0, -1, 0)))
        return hit[0].y if hit[0] is not None and hit[0].y > 0 else None

    def eyes(self, at, r, deep, color, lid, wide):
        """Both, each with a lid close about it: the ball, how deep it sits,
        and the ring's color, inner half width and how broad it is."""
        eye, ground = self.seen(*at), self.ground
        near = np.argmin(np.linalg.norm((ground - eye)[..., [0, 2]], axis=2) + (ground[..., 1] < 4e-3))
        look = unit(self.out.reshape(-1, 3)[near])
        face = np.array([eye[0], self.side_at(eye), eye[2]])
        ball = face - look * deep
        e1 = unit(np.cross(look, [0, 0, 1.0]))
        e2 = np.cross(e1, look)
        first = len(self.sheets)
        t, a = np.meshgrid(np.linspace(0, 0.95, 8), np.linspace(0, 2 * np.pi, 21), indexing="ij")
        n = np.cos(t)[..., None] * look + np.sin(t)[..., None] * (np.cos(a)[..., None] * e1 + np.sin(a)[..., None] * e2)
        self.sheet(EYES, ball + n * r, n, EYE, 0.9, 0.0, color, 0.0)
        # A little pointed before and behind.
        t, a = np.meshgrid(np.linspace(0, 1, 7), np.linspace(0, 2 * np.pi, 25), indexing="ij")
        half = (wide[0] + wide[1] * t) * (1 + 0.10 * np.cos(a) ** 4 * t)
        rise = 0.25e-3 + 0.50e-3 * np.sin(np.pi * np.clip(t * 1.15, 0, 1)) - 0.55e-3 * t - half ** 2 / 0.024
        round_ = np.cos(a)[..., None] * e1 + np.sin(a)[..., None] * e2
        p = face + rise[..., None] * look + half[..., None] * round_
        n = look + (t * 1.1 - 0.4)[..., None] * round_
        tint = np.array(lid) * (1 - 0.45 * step(0.70, 1.0, t))[..., None] * (0.35 + 0.65 * step(0.0, 0.25, t))[..., None]
        self.sheet(EYES, p, n, HORN, 0.75, 0.0, tint, 0.2)
        self.mirror(EYES, first)

    def bill(self, keys, thick, wide, share, color, root, rows=15, flat=0.70, fades=0.32):
        """One half of the bill along points of the side view; `share` is 1 for
        the upper and -1 for the lower."""
        t, a = np.meshgrid(np.linspace(0, 1, rows), np.linspace(0, 2 * np.pi, 15), indexing="ij")
        last = len(keys) - 1
        k = through(np.array(keys, float), t * last)
        mid = self.seen(k[..., 0], k[..., 1])
        line = self.seen(*np.array(keys, float).T)
        ahead = unit(through(line, np.clip(t * last + 0.05, 0, last)) - through(line, np.clip(t * last - 0.05, 0, last)))
        up = np.cross(ahead, np.array([0, 1.0, 0]))
        c, s = np.cos(a), np.sin(a)
        r = through(np.array(thick, float), t * last) * self.mm
        w = through(np.array(wide, float), t * last) * self.mm * 0.62
        p = mid + up * (c * r * np.where(c * share < 0, flat, 1.0))[..., None]
        p[..., 1] += w * s
        n = up * (c / np.maximum(r, 1e-5) * w)[..., None] + np.array([0, 1.0, 0]) * s[..., None]
        much = step(fades, 0.0, t)[..., None]
        self.sheet(SKIN, p, n, HORN, 0.95, 0.0, np.array(color) * (1 - much) + np.array(root) * much, 0.35 * t, 1.0)

    # ---- The folded wings ----

    def lies(self, low, high, beyond, bulge, shape=(61, 31)):
        """The folded wing's face between two edges in the side view: how far
        from the middle its tip is, and how it swells."""
        np_, nq = self.shape = shape
        pp, qq = np.meshgrid(np.linspace(0, 1, np_), np.linspace(0, 1, nq), indexing="ij")
        a, b = through(np.array(low, float), pp * (len(low) - 1)), through(np.array(high, float), pp * (len(high) - 1))
        flat = a + (b - a) * qq[..., None]
        face = self.seen(flat[..., 0], flat[..., 1])
        # Near the tail the tips lie close beside each other.
        lies = np.array([[self.side_at(q) or 0.0 for q in row] for row in face])
        lies = np.maximum(lies, beyond(pp, qq))
        for _ in range(14):
            soft = np.pad(lies, 1, mode="edge")
            lies = 0.5 * lies + 0.125 * (soft[2:, 1:-1] + soft[:-2, 1:-1] + soft[1:-1, 2:] + soft[1:-1, :-2])
        face[..., 1] = lies + bulge(pp, qq)
        self.face = face

    def wing(self, p, q):
        """From its bend to its tip, and from below up."""
        (np_, nq), face = self.shape, self.face
        p, q = np.clip(p, 0, 1) * (np_ - 1), np.clip(q, 0, 1) * (nq - 1)
        i, j = np.minimum(p.astype(int), np_ - 2), np.minimum(q.astype(int), nq - 2)
        f, g = (p - i)[..., None], (q - j)[..., None]
        return (face[i, j] * (1 - f) + face[i + 1, j] * f) * (1 - g) + (face[i, j + 1] * (1 - f) + face[i + 1, j + 1] * f) * g

    def wing_out(self, p, q):
        d = 0.035
        along = self.wing(np.minimum(p + d, 1), q) - self.wing(np.maximum(p - d, 0), q)
        up = self.wing(p, np.minimum(q + 2 * d, 1)) - self.wing(p, np.maximum(q - 2 * d, 0))
        return unit(np.cross(along, up))

    def plume(self, from_, to, half, kind, color, lift=(-0.5, 1.1), over=0.0, shape=None, rim=None, inner=None, tip=None):
        """A feather on the wing's face, over those behind it."""
        wing, wing_out = self.wing, self.wing_out
        ts, ws = shape or (LONG if kind == VANE else SOFT)
        t, v = np.meshgrid(ts, [-1, -0.88, -0.45, 0, 0.5, 1.0], indexing="ij")
        w = np.interp(t, ts, ws)
        # A little bowed, as they all are.
        p = from_[0] + (to[0] - from_[0]) * t
        q = from_[1] + (to[1] - from_[1]) * t + 0.03 * np.sin(np.pi * t)
        here = wing(np.clip(p, 0, 1), np.clip(q, 0, 1))
        ahead = unit(wing(np.array(to[0]), np.clip(np.array(to[1]), 0, 1)) - wing(np.array(from_[0]), np.clip(np.array(from_[1]), 0, 1)))
        n = wing_out(np.clip(p, 0, 1), np.clip(q, 0, 1))
        side = unit(np.cross(n, ahead))
        x = here + side * (v * w * half)[..., None]
        high = lift[0] + (lift[1] - lift[0]) * t - 0.10 * v - 0.35 * v * v * w + over
        # And it follows what is under it out to its edges.
        x = x + n * (high * 1e-3 - (v * w * half) ** 2 / 0.075)[..., None]
        turned = unit(n + side * (0.20 * v * w)[..., None] + ahead * 0.06)
        tint = np.asarray(color) * np.ones((*t.shape, 1))
        if inner is not None:
            # Of another color on the side that the next one covers.
            tint = np.where((v > -0.2)[..., None], np.asarray(inner), tint)
        if tip is not None:
            tint = tint + (np.asarray(tip) - tint) * step(0.66, 0.95, t)[..., None]
        if rim is not None:
            tint = np.where((v < -0.95)[..., None] | (t > 0.99)[..., None], np.asarray(rim), tint)
        self.sheet(WINGS, x, turned, kind, 0.92, v, tint, t)

    # ---- The file ----

    def write(self, out):
        b8 = lambda v: np.clip(np.round(np.asarray(v, float) * 255), 0, 255).astype("u1")
        s8 = lambda v: np.clip(np.round(np.asarray(v, float) * 127), -127, 127).astype("i1")
        i16 = lambda v: np.clip(np.round(np.asarray(v, float) * 200000 / self.coarse), -32767, 32767).astype("<i2")
        root = lambda c: np.sqrt(np.clip(c, 0, 1))
        turned = lambda v: np.array([v[0] * self.co - v[2] * self.si, 0, v[0] * self.si + v[2] * self.co])
        with open(out, "wb") as f:
            f.write(b"BIRD" + struct.pack("<2f", self.leans, self.coarse))
            # The head is level in the side view, the body is not.
            f.write(np.concatenate([self.a, self.da, turned(self.b - self.head), turned(self.db), self.head]).astype("<f4").tobytes())
            f.write(struct.pack("<I", len(self.sheets)))
            for part, p, n, kind, open_, side, color, along, bend in self.sheets:
                rows, across = p.shape[:2]
                f.write(bytes([part, rows, across, 0]))
                point = np.zeros(rows * across, [("p", "<i2", 3), ("n", "i1", 3), ("k", "u1"), ("o", "u1"), ("v", "i1"), ("c", "u1", 3), ("t", "u1"), ("s", "u1")])
                point["p"], point["n"], point["k"] = i16(p).reshape(-1, 3), s8(n).reshape(-1, 3), kind
                point["o"], point["v"], point["c"] = b8(open_).ravel(), s8(side).ravel(), b8(root(color)).reshape(-1, 3)
                point["t"], point["s"] = b8(along).ravel(), b8(bend).ravel()
                f.write(point.tobytes())
            f.write(struct.pack("<I", len(self.quills)))
            tiny = 5e-5 * self.coarse
            for at, way, out_, long, half, lift, open_, color, s0, s1, *more in self.quills:
                other, how = more or ((0, 0, 0), 0)
                f.write(i16(at).tobytes() + s8(way).tobytes() + s8(out_).tobytes())
                f.write(bytes([min(int(long / tiny + 0.5), 255), min(int(half / tiny + 0.5), 255), *b8([lift, open_]), *b8(root(color)), *b8([s0, s1]), *b8(root(other)), how]))
        points = sum(s[1].shape[0] * s[1].shape[1] for s in self.sheets)
        print(f"BIRD {out}: {len(self.sheets)} sheets of {points} points, {len(self.quills)} quills; head at {self.head.round(4)}, neck from {self.a.round(4)}")
