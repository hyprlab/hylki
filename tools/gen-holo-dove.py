# Builds data/holo/dove.mesh, the mourning dove in Holo Mode's Winter Woods.
#
#   blender -b --factory-startup --python tools/gen-holo-dove.py -- \
#       data/holo/dove.mesh
#
# The bird is one skin from the bill to the rump, drawn through sections that
# were measured on real birds, with its feathers laid over it from the bill
# back. The app bends that skin along the neck. Wings and tail are laid out
# feather by feather and stay stiff.
#
# The file, all little-endian: "DOVE", then the joints as f32 (where the neck
# leaves the body and its way there, where it comes to the head and its way
# there in the head's own axes, and the head's place), then three lists, each
# with its count as u32 before it:
#   sheets  part u8, rows u8, across u8, 0, then a point each:
#           place 3 i16 (200000 to the meter), way out 3 i8, kind u8,
#           open u8, side i8, color 3 u8 (square roots), along u8, bend u8
#   quills  place 3 i16, way 3 i8, out 3 i8, long, half width (50 um), lift
#           (1/255), open u8, color 3 u8, bend at its root and at its tip u8
# Sheets are grids. Places are in the axes of the part they belong to: 0 the
# skin, 1 the folded wings, 2 the tail, 3 the eyes.

import math
import struct
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT = ARGS[0]
rng = np.random.default_rng(11)

# Points are read off a side view, in pixels; the bird stands there with its
# back at 30 degrees. A wing of 145 mm sets the scale.
MM, MID, LEANS = 0.2675e-3, (440.0, 470.0), math.radians(30)
CO, SI = math.cos(LEANS), math.sin(LEANS)
DOWN, VANE, HORN, EYE = 20, 21, 22, 23
SKIN, WINGS, TAIL, EYES = 0, 1, 2, 3


def seen(x, y):
    """From the side view into the body's own axes: ahead, left, up."""
    a, b = (np.asarray(x, float) - MID[0]) * MM, (MID[1] - np.asarray(y, float)) * MM
    return np.stack([a * CO + b * SI, np.zeros_like(a), -a * SI + b * CO], -1)


def step(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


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


# ---- The skin ----

# Sections from the rump to the bill: their upper and lower ends in the side
# view, half their width, and how far down it is widest.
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
LAST = len(SECTIONS) - 1
SECT = np.array(SECTIONS, float)
EYE_AT, EAR_AT = (672, 114), (634, 157)


def skin(u, a):
    """The skin at a section and an angle from its back, to the left."""
    u, a = np.broadcast_arrays(np.asarray(u, float), np.asarray(a, float))
    k = through(SECT, u)
    top, low = seen(k[..., 0], k[..., 1]), seen(k[..., 2], k[..., 3])
    s, c = np.sin(a), np.cos(a)
    # A little fuller than an ellipse.
    full = 2.0 / (2.0 + 0.16 * step(1.0, 4.0, u))
    s, c = np.sign(s) * np.abs(s) ** full, np.sign(c) * np.abs(c) ** full
    f = k[..., 5:6]
    mid = top + (low - top) * f
    p = np.where(c[..., None] > 0, mid + (top - mid) * c[..., None], mid - (low - mid) * c[..., None])
    p[..., 1] = k[..., 4] * MM * s
    # The brow over the eye, the cheek below it, and the lore before it.
    side = step(0.25, 0.75, np.abs(s))
    for (x, y), wide, much in ((EYE_AT, 5.2, 0.9), ((652, 140), 6.0, 0.5), ((706, 128), 3.6, -0.7)):
        far = p - seen(x, y)
        far = np.hypot(far[..., 0], far[..., 2]) / (wide * 1e-3)
        p[..., 1] += np.sign(s) * side * much * 1e-3 * np.exp(-far * far)
    return p


def out_of(u, a):
    """The way out of the skin there."""
    u = np.clip(u, 0.06, LAST - 0.06)
    along, round_ = skin(u + 0.03, a) - skin(u - 0.03, a), skin(u, a + 0.02) - skin(u, a - 0.02)
    return unit(np.cross(along, round_))


# ---- The neck ----

# From one section to another the skin bends along a bow, the rest is stiff.
FROM, TO = 4.5, 10.6


def middle(u):
    k = through(SECT, u)
    return seen(k[..., 0] + (k[..., 2] - k[..., 0]) * 0.46, k[..., 1] + (k[..., 3] - k[..., 1]) * 0.46)


def bow(a, da, b, db, t):
    """As joints.rs has it."""
    pull = 0.9 * np.linalg.norm(b - a) + 0.006
    t = np.asarray(t, float)[..., None]
    t2, t3 = t * t, t * t * t
    return (2 * t3 - 3 * t2 + 1) * a + (t3 - 2 * t2 + t) * pull * da + (3 * t2 - 2 * t3) * b + (t3 - t2) * pull * db


HEAD_AT = seen(655, 125)
A, B = middle(FROM), middle(TO)
DA, DB = unit(middle(FROM + 0.5) - middle(FROM - 0.2)), unit(middle(TO + 0.3) - middle(TO - 0.6))
_t = np.linspace(0, 1, 400)
_line = bow(A, DA, B, DB, _t)
_u = np.linspace(FROM, TO, 200)
_s = _t[np.argmin(np.linalg.norm(middle(_u)[:, None] - _line[None], axis=2), axis=1)]
_s = np.maximum.accumulate(_s)
# It sets in softly: the breast is wide, and would fold.
_s = ((_s - _s[0]) / (_s[-1] - _s[0])) ** 1.35


def bends(u):
    return np.interp(u, _u, _s)


# ---- The paint ----

def paint(u, a, p, luck):
    """The color of a feather there, linear."""
    c = np.cos(a)
    back, belly = step(-0.05, 0.75, c), step(0.05, -0.65, c)
    col = lambda *v: np.array(v)[None]
    tan, rosy, gray = col(0.41, 0.250, 0.165), col(0.445, 0.268, 0.188), col(0.215, 0.158, 0.118)
    cream, crown, throat = col(0.55, 0.415, 0.280), col(0.285, 0.198, 0.145), col(0.58, 0.385, 0.255)
    lay = lambda base, over, much: base + (over - base) * np.asarray(much)[:, None]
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
    far = p - seen(*EAR_AT)
    ear = step(1.25, 0.75, np.hypot((far[:, 0] * CO - far[:, 2] * SI) / 5.2e-3, (far[:, 0] * SI + far[:, 2] * CO) / 1.9e-3)) * (np.abs(p[:, 1]) > 4e-3)
    base = lay(base, col(0.018, 0.016, 0.020), 0.93 * ear)
    return base * (0.955 + 0.09 * np.asarray(luck))[:, None]


# ---- What the file is made of ----

sheets, quills = [], []


def sheet(part, p, n, kind, open_, side, color, along, bend=0.0):
    rows, across = p.shape[:2]
    full = lambda v, k=None: np.broadcast_to(np.asarray(v, float), (rows, across) if k is None else (rows, across, k)).copy()
    sheets.append((part, p, unit(n), kind, full(open_), full(side), full(color, 3), full(along), full(bend)))


def mirror(part, first):
    for q in sheets[first:]:
        if q[0] == part:
            sheets.append((part, q[1][:, ::-1] * [1, -1, 1], q[2][:, ::-1] * [1, -1, 1], *[v if np.isscalar(v) else v[:, ::-1] for v in q[3:]]))


# What is seen between the feathers.
RINGS, SIDES = 84, 40
gu, ga = np.meshgrid(np.linspace(0, LAST, RINGS) ** 1.0, np.linspace(0, 2 * np.pi, SIDES + 1), indexing="ij")
gp, gn = skin(gu, ga), out_of(gu, ga)
gc = paint(gu.ravel(), ga.ravel(), gp.reshape(-1, 3), np.full(gu.size, 0.45)).reshape(RINGS, SIDES + 1, 3)
sheet(SKIN, gp - gn * 0.35e-3, gn, DOWN, 0.75, 0.5, gc * 0.82, 0.55, bends(gu))
# Its ends are shut.
for at, sign in ((0, -1), (LAST, 1)):
    ring = skin(np.full(SIDES + 1, at), np.linspace(0, 2 * np.pi, SIDES + 1))
    mid = ring[:-1].mean(0)
    p = np.stack([ring, np.repeat(mid[None], SIDES + 1, 0)][::-sign])
    sheet(SKIN, p, np.broadcast_to([sign * CO, 0, 0.0], p.shape), DOWN, 0.6, 0.5, [0.40, 0.27, 0.18], 0.5, 1.0 if at else 0.0)

# Feathers over all of it, in rows from the bill back.
SIZES = [9.0, 9.0, 8.8, 8.4, 7.8, 7.0, 6.4, 5.6, 4.7, 3.8, 3.1, 2.8, 2.7, 2.5, 2.3, 2.0]
u, odd = LAST - 0.10, 0
eye = seen(*EYE_AT)
while u > 0.10:
    size = float(np.interp(u, range(LAST + 1), SIZES)) * 1e-3
    ring = skin(np.full(65, u), np.linspace(0, 2 * np.pi, 65))
    many = max(int(np.linalg.norm(np.diff(ring, axis=0), axis=1).sum() / (size * 0.47)), 7)
    a = (np.arange(many) + 0.5 * odd + rng.uniform(-0.22, 0.22, many)) / many * 2 * np.pi
    here = np.clip(u + rng.uniform(-0.5, 0.5, many) * 0.10 * min(1, size / 5e-3), 0.05, LAST - 0.02)
    root, out = skin(here, a), out_of(here, a)
    speed = np.linalg.norm(skin(here - 0.05, a) - root, axis=1) / 0.05
    long = size * rng.uniform(1.15, 1.70, many)
    tip = np.maximum(here - long / np.maximum(speed, 1e-4), 0.0)
    near = np.maximum(here - 0.5 * long / np.maximum(speed, 1e-4), 0.0)
    way = unit(skin(near, a + rng.uniform(-0.04, 0.04, many)) - root + 1e-9)
    # Those at the rump go on over the roots of the tail.
    way = unit(way + np.array([-1.0, 0, 0]) * step(1.2, 0.3, here)[:, None])
    luck = rng.random(many)
    color = paint(here, a, root + way * long[:, None] * 0.5, luck)
    # None grow over the eye, or over the bill.
    far = np.linalg.norm((root + way * long[:, None] * 0.4 - eye)[:, [0, 2]], axis=1)
    keep = ~((far < 3.5e-3) & (np.abs(root[:, 1]) > 3e-3))
    for i in np.flatnonzero(keep):
        quills.append((root[i], way[i], out[i], long[i], size * rng.uniform(0.33, 0.42), 0.015 + 0.022 * rng.random(), 0.90 + 0.10 * rng.random(), color[i], bends(here[i]), bends(tip[i])))
    ds = np.linalg.norm(np.diff(skin(np.array([u, u - 0.05]), 1.2), axis=0)) / 0.05
    u -= size * 0.42 / max(ds, 2e-3)
    odd ^= 1

# The eye and the ring about it.
tree = BVHTree.FromPolygons([Vector(p) for p in gp.reshape(-1, 3)], [(i * (SIDES + 1) + j, i * (SIDES + 1) + j + 1, (i + 1) * (SIDES + 1) + j + 1, (i + 1) * (SIDES + 1) + j) for i in range(RINGS - 1) for j in range(SIDES)])


def side_at(p):
    """How far to the left the skin is, or nothing where there is none."""
    hit = tree.ray_cast(Vector((p[0], 0.2, p[2])), Vector((0, -1, 0)))
    return hit[0].y if hit[0] is not None and hit[0].y > 0 else None


R, DEEP = 4.6e-3, 3.55e-3
near = np.argmin(np.linalg.norm((gp - eye)[..., [0, 2]], axis=2) + (gp[..., 1] < 4e-3))
look = unit(gn.reshape(-1, 3)[near])
face_ = np.array([eye[0], side_at(eye), eye[2]])
ball = face_ - look * DEEP
e1 = unit(np.cross(look, [0, 0, 1.0]))
e2 = np.cross(e1, look)
first = len(sheets)
t, a = np.meshgrid(np.linspace(0, 0.95, 8), np.linspace(0, 2 * np.pi, 21), indexing="ij")
n = np.cos(t)[..., None] * look + np.sin(t)[..., None] * (np.cos(a)[..., None] * e1 + np.sin(a)[..., None] * e2)
sheet(EYES, ball + n * R, n, EYE, 0.9, 0.0, [0.014, 0.009, 0.007], 0.0)
# Lids: a pale ring close about it, a little pointed before and behind.
t, a = np.meshgrid(np.linspace(0, 1, 7), np.linspace(0, 2 * np.pi, 25), indexing="ij")
wide = (2.75e-3 + 0.90e-3 * t) * (1 + 0.10 * np.cos(a) ** 4 * t)
rise = 0.25e-3 + 0.50e-3 * np.sin(np.pi * np.clip(t * 1.15, 0, 1)) - 0.55e-3 * t - wide ** 2 / 0.024
round_ = np.cos(a)[..., None] * e1 + np.sin(a)[..., None] * e2
p = face_ + rise[..., None] * look + wide[..., None] * round_
n = look + (t * 1.1 - 0.4)[..., None] * round_
lid = np.array([0.33, 0.44, 0.49]) * (1 - 0.45 * step(0.70, 1.0, t))[..., None] * (0.35 + 0.65 * step(0.0, 0.25, t))[..., None]
sheet(EYES, p, n, HORN, 0.75, 0.0, lid, 0.2)
mirror(EYES, first)

# The bill, thin and bent at its tip, with a soft swelling over the nostrils.
t, a = np.meshgrid(np.linspace(0, 1, 15), np.linspace(0, 2 * np.pi, 15), indexing="ij")
UPPER = [(711, 143), (729, 149), (744, 157), (757, 168), (768, 185)]
LOWER = [(708, 148.5), (726, 154.5), (740.5, 162), (753, 171.5), (763.5, 181.5)]
for keys, thick, wide, share in ((UPPER, [8.0, 7.4, 6.4, 5.4, 1.0], [13.0, 11.0, 8.4, 6.6, 1.0], 1), (LOWER, [6.4, 5.4, 4.6, 3.4, 0.8], [12.0, 10.0, 7.4, 5.4, 0.8], -1)):
    k = through(np.array(keys, float), t * 4)
    mid = seen(k[..., 0], k[..., 1])
    ahead = unit(through(seen(*np.array(keys, float).T), np.clip(t * 4 + 0.05, 0, 4)) - through(seen(*np.array(keys, float).T), np.clip(t * 4 - 0.05, 0, 4)))
    up = np.cross(ahead, np.array([0, 1.0, 0]))
    c, s = np.cos(a), np.sin(a)
    r = through(np.array(thick, float), t * 4) * MM
    w = through(np.array(wide, float), t * 4) * MM * 0.62
    flat = np.where(c * share < 0, 0.70, 1.0)
    p = mid + up * (c * r * flat)[..., None]
    p[..., 1] += w * s
    n = up * (c / np.maximum(r, 1e-5) * w)[..., None] + np.array([0, 1.0, 0]) * s[..., None]
    pink = step(0.32, 0.0, t)[..., None]
    sheet(SKIN, p, n, HORN, 0.95, 0.0, np.array([0.052, 0.050, 0.058]) * (1 - pink) + np.array([0.20, 0.125, 0.125]) * pink, 0.35 * t, 1.0)

# ---- The folded wings ----

LOW = [(596, 338), (597, 385), (580, 430), (540, 468), (490, 499), (435, 526), (375, 548), (310, 570), (240, 594), (170, 611), (98, 622)]
HIGH = [(585, 322), (545, 301), (500, 293), (455, 301), (410, 322), (366, 352), (322, 388), (276, 430), (228, 475), (168, 533), (92, 614)]
NP, NQ = 61, 31
pp, qq = np.meshgrid(np.linspace(0, 1, NP), np.linspace(0, 1, NQ), indexing="ij")
low, high = through(np.array(LOW, float), pp * 10), through(np.array(HIGH, float), pp * 10)
flat = low + (high - low) * qq[..., None]
face = seen(flat[..., 0], flat[..., 1])
# Near the tail the tips lie close beside each other.
beyond = np.interp(pp, [0, 0.45, 0.62, 0.8, 1.0], [0, 24e-3, 21e-3, 14.5e-3, 6.5e-3]) * (1 - 0.30 * qq)
lies = np.array([[side_at(q) or 0.0 for q in row] for row in face])
lies = np.maximum(lies, beyond)
for _ in range(14):
    soft = np.pad(lies, 1, mode="edge")
    lies = 0.5 * lies + 0.125 * (soft[2:, 1:-1] + soft[:-2, 1:-1] + soft[1:-1, 2:] + soft[1:-1, :-2])
bulge = 3.4e-3 * step(0.0, 0.22, pp) * step(1.05, 0.45, pp) * np.sin(np.pi * np.clip(qq * 0.86 + 0.10, 0, 1)) ** 0.7 + 0.9e-3
face[..., 1] = lies + bulge


def wing(p, q):
    """The folded wing's face: from its bend to its tip, and from below up."""
    p, q = np.clip(p, 0, 1) * (NP - 1), np.clip(q, 0, 1) * (NQ - 1)
    i, j = np.minimum(p.astype(int), NP - 2), np.minimum(q.astype(int), NQ - 2)
    f, g = (p - i)[..., None], (q - j)[..., None]
    return (face[i, j] * (1 - f) + face[i + 1, j] * f) * (1 - g) + (face[i, j + 1] * (1 - f) + face[i + 1, j + 1] * f) * g


def wing_out(p, q):
    d = 0.035
    along = wing(np.minimum(p + d, 1), q) - wing(np.maximum(p - d, 0), q)
    up = wing(p, np.minimum(q + 2 * d, 1)) - wing(p, np.maximum(q - 2 * d, 0))
    return unit(np.cross(along, up))


SOFT = ([0.0, 0.25, 0.50, 0.74, 0.90, 1.0], [0.55, 0.92, 1.0, 0.90, 0.62, 0.14])
LONG = ([0.0, 0.16, 0.34, 0.52, 0.70, 0.85, 0.95, 1.0], [0.45, 0.85, 1.0, 1.0, 0.93, 0.74, 0.44, 0.08])


def plume(from_, to, half, kind, color, lift=(-0.5, 1.1), over=0.0, shape=None, rim=None):
    """A feather on the wing's face, over those behind it."""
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
    if rim is not None:
        tint = np.where((v < -0.95)[..., None] | (t > 0.99)[..., None], np.asarray(rim), tint)
    sheet(WINGS, x, turned, kind, 0.92, v, tint, t)


def about(color, much=0.10):
    return np.array(color) * rng.uniform(1 - much, 1 + much)


COVER, DARK = [0.232, 0.168, 0.124], [0.092, 0.074, 0.066]
first = len(sheets)
# What lies under them, so that nothing shows between two.
t, v = np.meshgrid(np.linspace(0.02, 0.70, 14), np.linspace(0.04, 0.96, 9), indexing="ij")
# Its lower edge draws back to the tip as the feathers over it do.
v = 0.96 - (0.96 - v) * (1 - 0.42 * step(0.34, 0.66, t))
sheet(WINGS, wing(t, v) - wing_out(t, v) * 0.9e-3, wing_out(t, v), DOWN, 0.4, 0.5, np.array(COVER) * 0.45, 0.4)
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
mirror(WINGS, first)

# ---- The tail ----

# About where it is joined, back along the body.
RUMP = seen(262, 540)
first = len(sheets)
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
        sheet(TAIL, np.stack([x, y, z], -1), n, VANE, 0.92, v, color, t)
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
    sheet(TAIL, np.stack([x, y, z], -1), n, DOWN, 0.85, v, about([0.215, 0.160, 0.122] if up > 0 else [0.58, 0.45, 0.32]), t)

# ---- The file ----

b8 = lambda v: np.clip(np.round(np.asarray(v, float) * 255), 0, 255).astype("u1")
s8 = lambda v: np.clip(np.round(np.asarray(v, float) * 127), -127, 127).astype("i1")
i16 = lambda v: np.clip(np.round(np.asarray(v, float) * 200000), -32767, 32767).astype("<i2")
root = lambda c: np.sqrt(np.clip(c, 0, 1))
turned = lambda v: np.array([v[0] * CO - v[2] * SI, 0, v[0] * SI + v[2] * CO])

with open(OUT, "wb") as f:
    f.write(b"DOVE")
    # The head is level in the side view, the body is not.
    f.write(np.concatenate([A, DA, turned(B - HEAD_AT), turned(DB), HEAD_AT]).astype("<f4").tobytes())
    f.write(struct.pack("<I", len(sheets)))
    for part, p, n, kind, open_, side, color, along, bend in sheets:
        rows, across = p.shape[:2]
        f.write(bytes([part, rows, across, 0]))
        point = np.zeros(rows * across, [("p", "<i2", 3), ("n", "i1", 3), ("k", "u1"), ("o", "u1"), ("v", "i1"), ("c", "u1", 3), ("t", "u1"), ("s", "u1")])
        point["p"], point["n"], point["k"] = i16(p).reshape(-1, 3), s8(n).reshape(-1, 3), kind
        point["o"], point["v"], point["c"] = b8(open_).ravel(), s8(side).ravel(), b8(root(color)).reshape(-1, 3)
        point["t"], point["s"] = b8(along).ravel(), b8(bend).ravel()
        f.write(point.tobytes())
    f.write(struct.pack("<I", len(quills)))
    for at, way, out, long, half, lift, open_, color, s0, s1 in quills:
        f.write(i16(at).tobytes() + s8(way).tobytes() + s8(out).tobytes())
        f.write(bytes([min(int(long / 5e-5 + 0.5), 255), min(int(half / 5e-5 + 0.5), 255), *b8([lift, open_]), *b8(root(color)), *b8([s0, s1])]))
points = sum(s[1].shape[0] * s[1].shape[1] for s in sheets)
print(f"DOVE {len(sheets)} sheets of {points} points, {len(quills)} quills; head at {HEAD_AT.round(4)}, neck from {A.round(4)}")
