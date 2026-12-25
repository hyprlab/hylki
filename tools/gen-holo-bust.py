# Builds data/holo/bust.mesh, the marble head in Holo Mode's Vaporwave scene.
#
#   blender -b --disable-autoexec human_base_meshes_bundle.blend \
#       --python tools/gen-holo-bust.py -- data/holo/bust.mesh [preview-prefix]
#
# The blend file is Blender's "Human Base Meshes" bundle (CC0, from
# https://www.blender.org/download/demo-files/#assets). Only its bald head is
# taken; the hair, the wreath, the gown and the socle are made here.
#
# The file: "BUST", the number of points and of corners (u32 each), the scale
# (f32), then per point three i16 of place, three i8 of normal, one u8 of
# shade and one u8 for what it is (0 marble, 1 gold), then the corners as
# u16. All little-endian.

import math
import random
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT = ARGS[0]
PREVIEW = ARGS[1] if len(ARGS) > 1 else None
POINTS = 26000
VOXEL = 0.0011

MIDDLE = 1.7859
# The middle of the skull, which the hair is laid out round.
HEART = Vector((0.0, -0.050, 0.785))

scene = bpy.data.scenes.new("bust")
bpy.context.window.scene = scene
dice = random.Random(11)


def add(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    mesh.update()
    thing = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(thing)
    return thing


def taken(name, finer):
    """A copy of one mesh of the bundle, in place and with its detail."""
    source = bpy.data.objects[name]
    thing = source.copy()
    thing.data = source.data.copy()
    scene.collection.objects.link(thing)
    for m in thing.modifiers:
        if m.type == "MULTIRES":
            m.levels = m.render_levels = m.total_levels
    if finer:
        thing.modifiers.new("finer", "SUBSURF").levels = finer
    bpy.context.view_layer.update()
    seen = thing.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = seen.to_mesh()
    points = [thing.matrix_world @ v.co - Vector((MIDDLE, 0, 0)) for v in mesh.vertices]
    faces = [tuple(p.vertices) for p in mesh.polygons]
    seen.to_mesh_clear()
    bpy.data.objects.remove(thing)
    return points, faces


def soft(a, b, x):
    x = min(max((x - a) / (b - a), 0.0), 1.0)
    return x * x * (3 - 2 * x)


# Pushes on the face: where, how wide, which way. A person's face, brought
# nearer the ideal one of the old sculptors: brow and nose in one line, large
# eyes with heavy lids, a small full mouth and a round chin.
PUSHES = [
    ((0, -0.1500, 0.7700), (0.0085, 0.02, 0.0110), (0, -0.0062, 0)),
    ((0, -0.1560, 0.7560), (0.0060, 0.02, 0.0100), (0, -0.0030, 0)),
    ((0, -0.1680, 0.7240), (0.0130, 0.012, 0.0090), (0, 0.0030, 0.0012)),
    ((0, -0.1560, 0.6980), (0.0120, 0.015, 0.0045), (0, -0.0022, 0.0006)),
    ((0, -0.1540, 0.6885), (0.0110, 0.015, 0.0045), (0, -0.0026, -0.0006)),
    ((0, -0.1450, 0.6620), (0.0160, 0.020, 0.0110), (0, -0.0030, 0)),
    ((0.030, -0.1330, 0.7800), (0.0150, 0.015, 0.0060), (0, -0.0030, 0)),
    ((-0.030, -0.1330, 0.7800), (0.0150, 0.015, 0.0060), (0, -0.0030, 0)),
    ((0.029, -0.1330, 0.7600), (0.0110, 0.03, 0.0065), (0, 0.0028, 0)),
    ((-0.029, -0.1330, 0.7600), (0.0110, 0.03, 0.0065), (0, 0.0028, 0)),
    ((0.045, -0.1150, 0.6900), (0.0180, 0.03, 0.0200), (-0.0010, 0, 0)),
    ((-0.045, -0.1150, 0.6900), (0.0180, 0.03, 0.0200), (0.0010, 0, 0)),
]


def modeled(p):
    moved = p.copy()
    for at, wide, way in PUSHES:
        q = [(p[i] - at[i]) / wide[i] for i in range(3)]
        by = math.exp(-0.5 * sum(c * c for c in q))
        moved += Vector(way) * by
    # The wings of the nose drawn in, the eyes opened wider.
    by = math.exp(-0.5 * (((p.y + 0.152) / 0.014) ** 2 + ((p.z - 0.722) / 0.013) ** 2 + (p.x / 0.022) ** 2))
    moved.x *= 1 - 0.20 * by
    for s in (-1, 1):
        off = p - Vector((0.0310 * s, -0.127, 0.7600))
        moved += off * 0.13 * math.exp(-0.5 * (off.length / 0.0165) ** 2)
    return moved


head, head_faces = taken("GEO-head_sculpting_realistic", 1)
head = [modeled(p) for p in head]
eyes = [taken(f"GEO-head_sculpting_realistic.sclera.{side}", 0) for side in "LR"]
eyes = [([modeled(p) for p in points], faces) for points, faces in eyes]
skin = BVHTree.FromPolygons(head, head_faces)

# How far the skull reaches from its middle, in every direction. The ears are
# left out, so that the hair runs over them.
UP, ROUND = 90, 180
reach = np.zeros((UP + 1, ROUND))
for i in range(UP + 1):
    for j in range(ROUND):
        tall, turn = math.pi * i / UP, 2 * math.pi * j / ROUND
        way = Vector((math.sin(tall) * math.cos(turn), math.sin(tall) * math.sin(turn), math.cos(tall)))
        oval = 1 / math.sqrt((way.x / 0.081) ** 2 + (way.y / 0.100) ** 2 + (way.z / 0.096) ** 2)
        hit = skin.ray_cast(HEART + way * 0.4, -way, 0.4)
        far = 0.4 - hit[3] if hit[0] else oval
        reach[i, j] = min(max(far, oval * 0.9), oval * 1.05)
for _ in range(6):
    ring = (np.roll(reach, 1, 1) + np.roll(reach, -1, 1)) / 4 + reach / 2
    reach[1:-1] = ring[1:-1] / 2 + (ring[:-2] + ring[2:]) / 4


def skull(way, off):
    way = way.normalized()
    i = math.acos(max(-1, min(1, way.z))) / math.pi * UP
    j = (math.atan2(way.y, way.x) / (2 * math.pi) * ROUND) % ROUND
    a, b = min(int(i), UP - 1), int(j) % ROUND
    u, v = i - a, j - int(j)
    c = (b + 1) % ROUND
    far = (reach[a, b] * (1 - v) + reach[a, c] * v) * (1 - u) + (reach[a + 1, b] * (1 - v) + reach[a + 1, c] * v) * u
    return HEART + way * (far + off)


def curve(knots, t):
    """A smooth line through the knots."""
    k = [knots[0] * 2 - knots[1]] + list(knots) + [knots[-1] * 2 - knots[-2]]
    s = t * (len(knots) - 1)
    i = min(int(s), len(knots) - 2)
    f = s - i
    a, b, c, d = k[i:i + 4]
    return 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f * f + (3 * b - a - 3 * c + d) * f ** 3)


def rope(path, radii, sides=8):
    """A closed tube along a path."""
    points, faces = [], []
    side = None
    for i, p in enumerate(path):
        way = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        if side is None:
            side = way.orthogonal().normalized()
        side = (side - way * side.dot(way)).normalized()
        other = way.cross(side)
        for k in range(sides):
            a = 2 * math.pi * k / sides
            points.append(p + (side * math.cos(a) + other * math.sin(a)) * radii[i])
    for i in range(len(path) - 1):
        for k in range(sides):
            n = (k + 1) % sides
            faces.append((i * sides + k, i * sides + n, (i + 1) * sides + n, (i + 1) * sides + k))
    faces.append(tuple(reversed(range(sides))))
    faces.append(tuple(range((len(path) - 1) * sides, len(path) * sides)))
    return points, faces


marble = []


def strand(path, radii):
    marble.append(rope(path, radii))


def lock(center, wide, strands, twist, steps=70, taper=(0.35, 0.5)):
    """A lock of hair: strands wound loosely round a line."""
    line = [center(i / (steps - 1)) for i in range(steps)]
    for k in range(strands):
        path, radii = [], []
        side = None
        for i, p in enumerate(line):
            t = i / (steps - 1)
            way = (line[min(i + 1, steps - 1)] - line[max(i - 1, 0)]).normalized()
            if side is None:
                side = way.orthogonal().normalized()
            side = (side - way * side.dot(way)).normalized()
            a = 2 * math.pi * (k / strands + twist * t)
            body = wide * (taper[0] + (1 - taper[0]) * soft(0, 0.12, t)) * (taper[1] + (1 - taper[1]) * soft(1, 0.8, t))
            path.append(p + (side * math.cos(a) + way.cross(side) * math.sin(a)) * body * 0.55)
            radii.append(body * 0.50)
        strand(path, radii)


# The hair, parted in the middle and drawn back in waves over the ears.
KNOT = Vector((0, 0.93, -0.20))
LOCKS = 15
for s in (-1, 1):
    for i in range(LOCKS):
        u = i / (LOCKS - 1)
        a = math.radians(27 + 100 * u ** 0.95)
        first = Vector((0.03 * s, -math.cos(a), math.sin(a)))
        near = [Vector((0.55 * s, -0.86, 0.42)), Vector((0.93 * s, -0.42, 0.02)), Vector((0.95 * s, 0.20, -0.30))]
        away = [Vector((0.16 * s, 0.70, 0.72)), Vector((0.22 * s, 0.86, 0.42)), Vector((0.20 * s, 0.95, 0.05))]
        knots = [first] + [n.normalized().lerp(f.normalized(), u ** 0.85) for n, f in zip(near, away)] + [KNOT + Vector((0.10 * s, 0, 0.12 * u))]
        phase = 0.55 * i + dice.uniform(-0.25, 0.25)
        lively = 1 - 0.55 * u
        lift = 0.0065 + 0.0055 * (1 - u) ** 2

        def center(t, knots=knots, phase=phase, lively=lively, lift=lift):
            way = curve(knots, t).normalized()
            along = (curve(knots, min(t + 0.01, 1)) - curve(knots, max(t - 0.01, 0))).normalized()
            across = way.cross(along).normalized()
            w = 2 * math.pi * 4.6 * t + phase
            calm = soft(0, 0.15, t) * soft(1, 0.85, t)
            off = lift * (0.55 + 0.45 * soft(0, 0.2, t)) + 0.0030 * math.cos(w) * calm * lively
            return skull(way, off) + across * 0.0042 * math.sin(w) * calm * lively

        lock(center, 0.0074 - 0.0012 * u, 4, 1.2 * s)

# What lies under the locks, so no scalp shows between them.
points, faces = [], []
for i in range(41):
    for j in range(80):
        tall, turn = math.pi * 0.80 * i / 40, 2 * math.pi * j / 80
        way = Vector((math.sin(tall) * math.cos(turn), math.sin(tall) * math.sin(turn), math.cos(tall)))
        # The hair line: high on the brow, low behind the ears.
        ahead = -way.y / max(math.hypot(way.x, way.y), 1e-6)
        line = 0.50 * soft(0.45, 0.95, ahead) + 0.16 * soft(-0.1, 0.5, ahead) - 0.26
        points.append(skull(way, -0.012 + 0.0155 * soft(line - 0.03, line + 0.08, way.z)))
for i in range(40):
    for j in range(80):
        n = (j + 1) % 80
        faces.append((i * 80 + j, (i + 1) * 80 + j, (i + 1) * 80 + n, i * 80 + n))
faces.append(tuple(40 * 80 + j for j in range(80)))
marble.append((points, faces))

# The knot at the back: a coil of three thick locks.
back = skull(KNOT, 0.010)
out = KNOT.normalized()
across = Vector((1, 0, 0))
down = out.cross(across).normalized()
for ringed, (wide, deep, turns) in enumerate(((0.026, 0.004, 1), (0.016, 0.015, 1), (0.005, 0.021, 1))):
    def center(t, wide=wide, deep=deep, turn=ringed):
        a = 2 * math.pi * t * 1.04 + turn
        return back + (across * math.cos(a) * 1.12 + down * math.sin(a)) * wide + out * deep
    lock(center, 0.0108, 5, 3.0, 60, (0.9, 0.9))

# Two ringlets on each side fall from behind the ear to the shoulder.
for s in (-1, 1):
    for n, (x, y, long, turns) in enumerate(((0.064, -0.030, 0.150, 5.5), (0.058, -0.008, 0.128, 4.6))):
        top = Vector((x * s, y, 0.752))
        def center(t, top=top, long=long, turns=turns, s=s, n=n):
            z = top.z - long * t
            p = Vector((top.x + s * (0.010 * t + 0.020 * soft(0.55, 1.0, t)), top.y - 0.030 * soft(0.5, 1, t), z))
            hit = skin.find_nearest(p)
            clear = (p - hit[0]).dot(hit[1])
            if clear < 0.008:
                p += hit[1] * (0.008 - clear)
            a = 2 * math.pi * turns * t * s + n
            wide = 0.0062 * soft(0, 0.15, t) * (1 - 0.45 * t)
            return p + Vector((math.cos(a), math.sin(a), 0)) * wide
        lock(center, 0.0062, 3, 2.0 * s, 90, (0.6, 0.15))

# The gown: the shoulders over again, a little further out and laid in folds
# that hang from pin to pin.
def fold(p):
    """How far the cloth stands off the skin there."""
    wide = min(abs(p.x) / 0.098, 1.4)
    ahead = soft(0.0, -0.075, p.y)
    drop = p.z - (0.040 * wide ** 1.7 * ahead + 0.006 * wide * (1 - ahead))
    neck = 0.549 * ahead + 0.578 * (1 - ahead)
    pitch = 0.0108 - 0.0036 * min(wide, 1)
    u = (neck - drop) / pitch + 0.30 * math.sin(p.x * 48 + 1) + 0.10 * math.sin(p.x * 110 + p.z * 60)
    ridge = 0.5 + 0.5 * math.cos(2 * math.pi * u)
    tall = 0.0040 * (0.7 + 0.3 * math.sin(1.9 * math.floor(u + 0.5)))
    tall *= 1 - 0.8 * soft(0.95, 1.25, wide)
    return -0.004 + soft(-0.35, 0.05, u) * (0.0058 + tall * ridge ** 1.4)


low = [face for face in head_faces if all(head[k].z < 0.625 for k in face)]
used = sorted({k for face in low for k in face})
place = {k: i for i, k in enumerate(used)}
cloth = add("cloth", [head[k] for k in used], [tuple(place[k] for k in face) for face in low])
cloth.modifiers.new("finer", "SUBSURF").levels = 2
bpy.context.view_layer.update()
sewn = cloth.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
outside = [v.co + v.normal * fold(v.co) for v in sewn.vertices]
inside = [v.co - v.normal * 0.006 for v in sewn.vertices]
count = len(outside)
faces = [tuple(p.vertices) for p in sewn.polygons]
sides = {}
for face in faces:
    for i, k in enumerate(face):
        n = face[(i + 1) % len(face)]
        if (n, k) in sides:
            del sides[(n, k)]
        else:
            sides[(k, n)] = True
marble.append((outside + inside, faces + [tuple(count + k for k in reversed(face)) for face in faces]
               + [(n, k, count + k, count + n) for k, n in sides]))

# The head made solid: every open edge is closed to a point within, and the
# hem of the shoulders gets a rounded rim.
edges = {}
for face in head_faces:
    for i, k in enumerate(face):
        n = face[(i + 1) % len(face)]
        if (n, k) in edges:
            del edges[(n, k)]
        else:
            edges[(k, n)] = True
follow = dict(edges.keys())
solid, solid_faces = list(head), list(head_faces)
while follow:
    first, k = next(iter(follow.items()))
    ring = [first]
    del follow[first]
    while k != first and k in follow:
        ring.append(k)
        k = follow.pop(k)
    print("BUST ring", len(ring))
    mean = sum((head[k] for k in ring), Vector()) / len(ring)
    hem = mean.z < 0.62
    mean += Vector((0, 0, 0.012)) if hem else Vector((0, 0.020, 0))
    solid.append(mean)
    for i, k in enumerate(ring):
        solid_faces.append((ring[(i + 1) % len(ring)], k, len(solid) - 1))
    if hem:
        strand([head[k] + (mean - head[k]) * 0.03 for k in ring + ring[:2]], [0.0072] * (len(ring) + 2))
marble.append((solid, solid_faces))
marble.extend(eyes)


def lathe(line, middle, sides=72):
    points = [Vector((middle[0] + r * math.cos(2 * math.pi * k / sides), middle[1] + r * math.sin(2 * math.pi * k / sides), z))
              for r, z in line for k in range(sides)]
    faces = [(i * sides + k, i * sides + (k + 1) % sides, (i + 1) * sides + (k + 1) % sides, (i + 1) * sides + k)
             for i in range(len(line) - 1) for k in range(sides)]
    faces += [tuple(reversed(range(sides))), tuple(range((len(line) - 1) * sides, len(line) * sides))]
    return points, faces


# All of it grown into one skin.
points, faces = [], []
for p, f in marble:
    base = len(points)
    points += p
    faces += [tuple(base + i for i in face) for face in f]
whole = add("whole", points, faces)
bpy.context.view_layer.objects.active = whole
grown = whole.modifiers.new("grown", "REMESH")
grown.mode = "VOXEL"
grown.voxel_size = VOXEL
grown.adaptivity = 0
even = whole.modifiers.new("even", "LAPLACIANSMOOTH")
even.iterations = 2
even.lambda_factor = 0.35
bpy.context.view_layer.update()
fine = bpy.data.meshes.new_from_object(whole.evaluated_get(bpy.context.evaluated_depsgraph_get()))
print("BUST fine", len(fine.vertices))

# Loose crumbs inside the skin go.
b = bmesh.new()
b.from_mesh(fine)
b.verts.ensure_lookup_table()
seen, parts = set(), []
for v in b.verts:
    if v.index in seen:
        continue
    heap, part = [v], []
    seen.add(v.index)
    while heap:
        w = heap.pop()
        part.append(w)
        for e in w.link_edges:
            o = e.other_vert(w)
            if o.index not in seen:
                seen.add(o.index)
                heap.append(o)
    parts.append(part)
parts.sort(key=len, reverse=True)
print("BUST parts", [len(p) for p in parts[:8]])
bmesh.ops.delete(b, geom=[v for part in parts[1:] for v in part], context="VERTS")
b.to_mesh(fine)
b.free()
fine_tree = BVHTree.FromPolygons([v.co for v in fine.vertices], [tuple(p.vertices) for p in fine.polygons])
fine_normals = [v.normal.copy() for v in fine.vertices]
fine_corners = [tuple(p.vertices) for p in fine.polygons]

plain = bpy.data.objects.new("plain", fine)
scene.collection.objects.link(plain)
few = plain.modifiers.new("few", "DECIMATE")
few.ratio = POINTS * 2 / sum(len(p.vertices) - 2 for p in fine.polygons)
few.use_collapse_triangulate = True
bpy.context.view_layer.update()
light = bpy.data.meshes.new_from_object(plain.evaluated_get(bpy.context.evaluated_depsgraph_get()))
places = [v.co.copy() for v in light.vertices]
corners = [tuple(p.vertices) for p in light.polygons]
kinds = [0] * len(places)

# Shading comes from the fine skin: the mean of the normals about the spot.
normals = []
for v in light.vertices:
    spot, normal, face, _ = fine_tree.find_nearest(v.co)
    total = Vector()
    for k in fine_corners[face]:
        total += fine_normals[k]
    normals.append(total.normalized() if total.length > 0 else v.normal.copy())

# The wreath: two sprays of laurel that meet over the brow, and the pins of
# the gown. They are gold, so they stay out of the skin.
gold_points, gold_faces = [], []


def gild(points, faces):
    base = len(gold_points)
    gold_points.extend(points)
    gold_faces.extend(tuple(base + i for i in f) for f in faces)


def leaf(root, way, up, long, wide):
    way = way.normalized()
    side = way.cross(up).normalized()
    up = side.cross(way)
    points, faces = [], []
    for i in range(7):
        t = i / 6
        w = wide * math.sin(math.pi * min(t * 0.93 + 0.07, 1)) ** 0.8 * (1 - 0.35 * t)
        spine = root + way * long * t + up * long * (0.42 * t - 0.36 * t * t)
        points += [spine - side * w + up * w * 0.35, spine, spine + side * w + up * w * 0.35, spine - up * 0.0009]
    for i in range(6):
        a, n = i * 4, i * 4 + 4
        faces += [(a, a + 1, n + 1, n), (a + 1, a + 2, n + 2, n + 1), (a + 2, a + 3, n + 3, n + 2), (a + 3, a, n, n + 3)]
    gild(points, faces)


hair_tree = fine_tree


def crown(t, s, off):
    """A point of the wreath's line, laid on the hair."""
    turn = math.radians(-90 + s * (4 + 160 * t))
    rise = 0.62 - 0.40 * t - 0.12 * math.sin(math.pi * t)
    way = Vector((math.cos(turn), math.sin(turn), rise)).normalized()
    hit = hair_tree.ray_cast(HEART + way * 0.4, -way, 0.4)
    return Vector(hit[0]) + way * off, way


for s in (-1, 1):
    stem = [crown(i / 50, s, 0.0015)[0] for i in range(51)]
    for _ in range(4):
        stem = [stem[0]] + [(stem[i - 1] + stem[i] * 2 + stem[i + 1]) / 4 for i in range(1, 50)] + [stem[-1]]
    gild(*rope(stem, [0.0016] * 51, 6))
    for i in range(17):
        t = (i + 0.4) / 17
        k = min(int(t * 50), 49)
        here, way = stem[k], crown(t, s, 0)[1]
        ahead = (stem[max(k - 1, 0)] - stem[min(k + 1, 50)]).normalized()
        over = way.cross(ahead).normalized()
        for lean, long in ((0.75, 0.031), (-0.75, 0.029), (0.05, 0.030)):
            lean += dice.uniform(-0.1, 0.1)
            leaf(here + way * (0.001 if lean else 0.003), ahead + over * lean + way * (0.32 + (0.12 if abs(lean) < 0.2 else 0)), way,
                 long * dice.uniform(0.9, 1.08), 0.0062)
        if i % 3 == 1:
            berry = here + way * 0.005 + over * dice.choice((-0.006, 0.006))
            line = [(0.0034 * math.sin(math.pi * q / 6) + 1e-5, 0.0034 * -math.cos(math.pi * q / 6)) for q in range(7)]
            p, f = lathe(line, (0, 0), 8)
            gild([v + berry for v in p], f)

for s in (-1, 1):
    at = skin.find_nearest(Vector((0.096 * s, -0.052, 0.590)))[0]
    out = Vector((0.45 * s, -0.62, 0.62)).normalized()
    lay = out.to_track_quat("Z", "Y").to_matrix()
    line = [(0.0145, -0.003), (0.0150, 0.001), (0.0135, 0.0032), (0.0112, 0.0022), (0.0100, 0.0030), (0.0070, 0.0058), (0.0030, 0.0070), (0.0002, 0.0073)]
    p, f = lathe(line, (0, 0), 28)
    gild([lay @ v + at + out * 0.009 for v in p], f)

trim = add("trim", gold_points, gold_faces)
b = bmesh.new()
b.from_mesh(trim.data)
bmesh.ops.triangulate(b, faces=b.faces)
b.to_mesh(trim.data)
b.free()
trim.data.update()
base = len(places)
places += [v.co.copy() for v in trim.data.vertices]
# The tip of a berry is a ring too small to face anywhere, so it faces as what
# is about it does.
about = [[] for _ in trim.data.vertices]
for e in trim.data.edges:
    k, n = e.vertices
    about[k].append(n)
    about[n].append(k)
facing = [v.normal.copy() for v in trim.data.vertices]
for _ in range(3):
    facing = [n if n.length > 0.5 else sum((facing[k] for k in near), Vector()).normalized() for n, near in zip(facing, about)]
normals += facing
kinds += [1] * len(trim.data.vertices)
corners += [tuple(base + k for k in p.vertices) for p in trim.data.polygons]

# The turned socle it stands on, with its edges kept sharp.
SOCLE = [[(0.0001, 0.418), (0.074, 0.418)], [(0.074, 0.418), (0.074, 0.431)], [(0.074, 0.431), (0.0665, 0.4325)],
         [(0.0665, 0.4325), (0.0690, 0.4345), (0.0703, 0.4375), (0.0703, 0.4410), (0.0690, 0.4440), (0.0662, 0.4458)],
         [(0.0662, 0.4458), (0.0600, 0.4465)],
         [(0.0600, 0.4465), (0.0530, 0.4500), (0.0465, 0.4560), (0.0420, 0.4640), (0.0400, 0.4720), (0.0398, 0.4790), (0.0412, 0.4850)],
         [(0.0412, 0.4850), (0.0450, 0.4862), (0.0474, 0.4888), (0.0480, 0.4920), (0.0470, 0.4950), (0.0440, 0.4970)],
         [(0.0440, 0.4970), (0.0400, 0.5050), (0.0370, 0.5200), (0.0350, 0.5450)]]
for part in SOCLE:
    sides, base = 72, len(places)
    for i, (r, z) in enumerate(part):
        (r0, z0), (r1, z1) = part[max(i - 1, 0)], part[min(i + 1, len(part) - 1)]
        run = math.hypot(r1 - r0, z1 - z0)
        for k in range(sides):
            a = 2 * math.pi * k / sides
            places.append(Vector((r * math.cos(a), r * math.sin(a) - 0.045, z)))
            normals.append(Vector(((z1 - z0) / run * math.cos(a), (z1 - z0) / run * math.sin(a), -(r1 - r0) / run)))
            kinds.append(0)
    for i in range(len(part) - 1):
        for k in range(sides):
            n = (k + 1) % sides
            a, b, c, d = base + i * sides + k, base + i * sides + n, base + (i + 1) * sides + n, base + (i + 1) * sides + k
            corners += [(a, b, c), (a, c, d)]

# How much of the sky each point sees.
every = BVHTree.FromPolygons(places, corners)
rays = []
for i in range(72):
    z = (i + 0.5) / 72
    a = i * 2.399963
    r = math.sqrt(1 - z)
    rays.append(Vector((r * math.cos(a), r * math.sin(a), math.sqrt(z))))
shade = []
for p, n in zip(places, normals):
    lay = n.to_track_quat("Z", "Y").to_matrix()
    free = 0.0
    for r in rays:
        hit = every.ray_cast(p + n * 0.0012, lay @ r, 0.11)
        free += 1 if hit[0] is None else min(hit[3] / 0.11, 1) ** 1.5 * 0.7
    shade.append(free / len(rays))

# Standing on nought, the axis of the socle in the middle.
places = [p - Vector((0, -0.045, 0.418)) for p in places]
scale = max(max(abs(c) for c in p) for p in places)
print("BUST", len(places), "points", len(corners), "faces", "high", max(p.z for p in places), "shade", min(shade), max(shade))
assert len(places) < 65536
assert all(n.length > 0.9 for n in normals)
with open(OUT, "wb") as f:
    f.write(b"BUST" + struct.pack("<IIf", len(places), len(corners) * 3, scale))
    for p, n, s, k in zip(places, normals, shade, kinds):
        f.write(struct.pack("<3h3bBB", *(round(c / scale * 32767) for c in p), *(round(c * 127) for c in n), round(min(s, 1) * 255), k))
    f.write(np.array(corners, dtype="<u2").tobytes())

if PREVIEW:
    for thing in list(scene.collection.objects):
        scene.collection.objects.unlink(thing)
    shown = add("shown", places, corners)
    shown.data.normals_split_custom_set_from_vertices([tuple(n) for n in normals])
    for name, color, metal, rough in (("marble", (0.82, 0.80, 0.78, 1), 0, 0.45), ("gold", (0.95, 0.62, 0.22, 1), 1, 0.3)):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        q = m.node_tree.nodes["Principled BSDF"].inputs
        q["Base Color"].default_value, q["Metallic"].default_value, q["Roughness"].default_value = color, metal, rough
        shown.data.materials.append(m)
    for p in shown.data.polygons:
        p.use_smooth = True
        p.material_index = kinds[p.vertices[0]]
    scene.world = bpy.data.worlds.new("w")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.25, 0.27, 0.35, 1)
    mid = Vector((0, 0, 0.235))
    lamp = bpy.data.lights.new("l", "AREA")
    lamp.energy, lamp.size = 22, 0.4
    lit = bpy.data.objects.new("l", lamp)
    scene.collection.objects.link(lit)
    lit.location = mid + Vector((-0.8, -1.1, 0.9))
    lit.rotation_euler = (mid - lit.location).to_track_quat("-Z", "Y").to_euler()
    view = bpy.data.cameras.new("c")
    view.type, view.ortho_scale = "ORTHO", 0.50
    seen = bpy.data.objects.new("c", view)
    scene.collection.objects.link(seen)
    scene.camera = seen
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.render.resolution_x, scene.render.resolution_y = 720, 860
    for name, turn in (("f", 0), ("q", -38), ("s", -90), ("b", 150)):
        a = math.radians(turn)
        way = Vector((math.sin(a), -math.cos(a), 0.04))
        seen.location = mid + way * 3
        seen.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"{PREVIEW}-{name}.png"
        bpy.ops.render.render(write_still=True)
