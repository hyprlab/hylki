# Builds data/holo/bust.mesh, the head of David in Holo Mode's Vaporwave scene.
#
#   blender -b --disable-autoexec --python tools/gen-holo-bust.py -- \
#       david.stl data/holo/bust.mesh [preview-prefix]
#
# david.stl is the scan of the plaster cast KAS2232 of Michelangelo's David in
# the Statens Museum for Kunst, Copenhagen, which is in the public domain:
# https://commons.wikimedia.org/wiki/File:Michelangelo_Buonarroti,_Hoved_fra_statuen_af_David,_,_KAS2232,_Statens_Museum_for_Kunst,_3D_model.stl
# It is made of fewer faces here, has blank eyes, and stands on a turned socle.
#
# The file: "BUST", the number of points and of corners (u32 each), the scale
# (f32), then per point three i16 of place, three i8 of normal and one u8 of
# shade, then the corners as u16. All little-endian.

import math
import struct
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.interpolate import poly_3d_calc

ARGS = sys.argv[sys.argv.index("--") + 1:]
SCAN, OUT = ARGS[:2]
PREVIEW = ARGS[2] if len(ARGS) > 2 else None
POINTS = 38000
# How high the cast is here, and how high the socle under it.
HIGH, UNDER = 0.390, 0.0850

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def add(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    mesh.update()
    thing = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(thing)
    return thing


bpy.ops.wm.stl_import(filepath=SCAN)
cast = bpy.context.selected_objects[0]
fine = cast.data
# The chest comes to face -y, and what it rests on stands on the socle.
low, high = (pick(v.co.z for v in fine.vertices) for pick in (min, max))
by = HIGH / (high - low)
fine.transform(Matrix.Translation((0, 0, UNDER)) @ Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Scale(by, 4) @ Matrix.Translation((0, 0, -low)))
fine.update()
# The eyes are left blank, as on older statues: the pupils and the rings of
# the irises are filled up to the ball of the eye. Each eye is seen from right
# before the face, from a middle near it: where that is, and what the lids
# leave open of it, in units of a 960th of 3.36 cm across and up.
AHEAD = Vector((math.sin(math.radians(55)), -math.cos(math.radians(55)), 0))
ASIDE, UNIT = Vector((-AHEAD.y, AHEAD.x, 0)), 0.0336 / 960
FACE = Vector((-0.134936, 0.129831, 0.360000))
EYES = [
    ((-245, -190), [(-370, 85), (-300, 108), (-180, 126), (-10, 146), (120, 145), (220, 136), (288, 103), (312, 75), (298, 20), (302, -14),
                    (260, -48), (170, -93), (60, -138), (-60, -168), (-160, -170), (-240, -153), (-310, -118), (-360, -68), (-390, -8), (-395, 50)]),
    ((200, -160), [(-402, 4), (-300, 63), (-180, 108), (-60, 133), (40, 143), (140, 160), (240, 166), (320, 153), (375, 123), (403, 83), (408, 38),
                   (408, -2), (380, -52), (320, -97), (240, -132), (120, -152), (0, -152), (-100, -137), (-180, -117), (-280, -77), (-360, -52)]),
]


def inside(p, ring):
    """How far within the ring the points are; less than nought is outside."""
    far, in_ = np.full(len(p), 1e9), np.zeros(len(p), bool)
    for (ax, ay), (bx, by_) in zip(ring, ring[1:] + ring[:1]):
        dx, dy = bx - ax, by_ - ay
        t = np.clip(((p[:, 0] - ax) * dx + (p[:, 1] - ay) * dy) / (dx * dx + dy * dy), 0, 1)
        far = np.minimum(far, np.hypot(p[:, 0] - ax - t * dx, p[:, 1] - ay - t * dy))
        if dy:
            in_ ^= ((ay > p[:, 1]) != (by_ > p[:, 1])) & (p[:, 0] < dx * (p[:, 1] - ay) / dy + ax)
    return np.where(in_, far, -far)


spots = np.empty(len(fine.vertices) * 3, "f4")
fine.vertices.foreach_get("co", spots)
spots = spots.reshape(-1, 3).astype("f8")
blank = {}
# Which points hang together, and where the faces that are kept are wanted
# most.
edges = np.empty(len(fine.edges) * 2, "i4")
fine.edges.foreach_get("vertices", edges)
edges = edges.reshape(-1, 2)
keen = np.zeros(len(spots))
for (across, up), ring in EYES:
    # The middles were found on a picture four times as coarse.
    middle = np.array(FACE + (ASIDE * across + Vector((0, 0, up))) * UNIT * 4)
    off = (spots - middle) / UNIT
    x, y, z = off @ np.array(ASIDE), off[:, 2], off @ np.array(AHEAD)
    deep = inside(np.stack([x, y], 1), ring)
    front = z > np.median(z[(deep > 40) & (np.abs(z) < 3000)]) - 200
    here = (deep > 0) & front & (np.abs(z) < 3000)
    # The ball: z over x and y, with what lies far off it left out bit by bit.
    base = np.stack([np.ones(len(x)), x, y, x * x, x * y, y * y], 1)
    used = here & (deep > 14)
    for _ in range(12):
        fit = np.linalg.lstsq(base[used], z[used], rcond=None)[0]
        gone = z - base @ fit
        # What was cut away lies behind the ball, never before it.
        used = here & (deep > 14) & (gone > -5) & (gone < 9)
    part = np.clip((deep - 2) / 30, 0, 1)
    part = np.where(here, part * part * (3 - 2 * part), 0)
    # The walls of the pupils would lie folded on the ball: they are spread
    # out over it, every point to the middle of those about it.
    plain = np.nonzero(here & (deep > 24))[0]
    at = {int(k): n for n, k in enumerate(plain)}
    ties = [[] for _ in plain]
    for a, b in edges[np.isin(edges[:, 0], plain) & np.isin(edges[:, 1], plain)]:
        ties[at[int(a)]].append(int(b))
        ties[at[int(b)]].append(int(a))
    loose = [(int(k), t) for k, t, d in zip(plain, ties, deep[plain]) if d > 34 and t]
    flat = np.stack([x, y], 1)
    for _ in range(400):
        for k, t in loose:
            flat[k] = flat[t].mean(0)
    x, y = flat[:, 0], flat[:, 1]
    ball = np.stack([np.ones(len(x)), x, y, x * x, x * y, y * y], 1) @ fit
    z = np.where(here, z + (ball - z) * part, z)
    moved = np.nonzero(here)[0]
    spots[moved] = middle + (np.outer(x, np.array(ASIDE)) + np.outer(y, (0, 0, 1)) + np.outer(z, np.array(AHEAD)))[moved] * UNIT
    lean = np.stack([-(fit[1] + 2 * fit[3] * x + fit[4] * y), -(fit[2] + fit[4] * x + 2 * fit[5] * y)], 1)
    for k in np.nonzero(part > 0.85)[0]:
        blank[int(k)] = (ASIDE * float(lean[k, 0]) + Vector((0, 0, float(lean[k, 1]))) + AHEAD).normalized()
    # The rim, where moved and unmoved points meet, is evened out: every point
    # goes toward the middle of those about it. Then the lids, whose edges the
    # scan leaves with teeth a point wide: there every step in is followed by
    # one out again, which takes the teeth and leaves the lid as thick as it was.
    about = (np.abs(gone) < 600) & front
    rim = np.clip(1 - np.abs(deep - 8) / 34, 0, 1) * about
    lids = np.clip(np.minimum((deep + 190) / 60, (40 - deep) / 30), 0, 1) * about
    for band, steps in ((rim, [0.6] * 20), (lids, [0.6, -0.62] * 25 + [0.5] * 2)):
        a, b = edges[(band[edges[:, 0]] > 0) | (band[edges[:, 1]] > 0)].T
        many = np.maximum(np.bincount(a, minlength=len(spots)) + np.bincount(b, minlength=len(spots)), 1)
        for step in steps:
            mean = np.stack([np.bincount(a, spots[b, c], len(spots)) + np.bincount(b, spots[a, c], len(spots)) for c in range(3)], 1) / many[:, None]
            spots += (mean - spots) * (band * step)[:, None]
    # The lids are worth more of the few faces there are than the bare ball.
    keen = np.maximum(keen, np.clip((deep + 90) / 60, 0, 1) * np.where(deep > 30, 0.5, 1) * (np.abs(gone) < 400))
fine.vertices.foreach_set("co", spots.astype("f4").ravel())
fine.update()

rests = [v.co for v in fine.vertices if v.co.z < UNDER + 0.0015]
FOOT = Vector([(min(p[c] for p in rests) + max(p[c] for p in rests)) / 2 for c in range(3)])
print("BUST foot", FOOT, "of", len(fine.vertices))
fine_tree = BVHTree.FromPolygons([v.co for v in fine.vertices], [tuple(p.vertices) for p in fine.polygons])
fine_normals = [blank.get(v.index) or v.normal.copy() for v in fine.vertices]
fine_corners = [tuple(p.vertices) for p in fine.polygons]

few = cast.modifiers.new("few", "DECIMATE")
group = cast.vertex_groups.new(name="keen")
for k in np.nonzero(keen > 0)[0]:
    group.add([int(k)], float(keen[k]), "REPLACE")
few.vertex_group, few.vertex_group_factor, few.invert_vertex_group = "keen", 2.0, True
few.ratio = POINTS * 2 / len(fine.polygons)
few.use_collapse_triangulate = True
bpy.context.view_layer.update()
light = bpy.data.meshes.new_from_object(cast.evaluated_get(bpy.context.evaluated_depsgraph_get()))
places = [v.co.copy() for v in light.vertices]
corners = [tuple(p.vertices) for p in light.polygons]

# Shading comes from the scan, as it is at that very spot.
normals = []
for v in light.vertices:
    spot, _, face, _ = fine_tree.find_nearest(v.co)
    parts = poly_3d_calc([fine.vertices[k].co for k in fine_corners[face]], spot)
    total = sum((fine_normals[k] * w for k, w in zip(fine_corners[face], parts)), Vector())
    normals.append(total.normalized() if total.length > 0.1 else v.normal.copy())

# The turned socle it stands on, with its edges kept sharp.
SOCLE = [[(0.0001, 0.0000), (0.074, 0.0000)], [(0.074, 0.0000), (0.074, 0.0130)], [(0.074, 0.0130), (0.0665, 0.0145)],
         [(0.0665, 0.0145), (0.0690, 0.0165), (0.0703, 0.0195), (0.0703, 0.0230), (0.0690, 0.0260), (0.0662, 0.0278)],
         [(0.0662, 0.0278), (0.0600, 0.0285)],
         [(0.0600, 0.0285), (0.0530, 0.0320), (0.0465, 0.0380), (0.0420, 0.0460), (0.0400, 0.0540), (0.0398, 0.0610), (0.0412, 0.0670)],
         [(0.0412, 0.0670), (0.0450, 0.0682), (0.0474, 0.0708), (0.0480, 0.0740), (0.0470, 0.0770), (0.0440, 0.0790)],
         [(0.0440, 0.0790), (0.0440, 0.0850), (0.0001, 0.0850)]]
for part in SOCLE:
    sides, base = 72, len(places)
    for i, (r, z) in enumerate(part):
        (r0, z0), (r1, z1) = part[max(i - 1, 0)], part[min(i + 1, len(part) - 1)]
        run = math.hypot(r1 - r0, z1 - z0)
        for k in range(sides):
            a = 2 * math.pi * k / sides
            places.append(Vector((r * math.cos(a) + FOOT.x, r * math.sin(a) + FOOT.y, z)))
            normals.append(Vector(((z1 - z0) / run * math.cos(a), (z1 - z0) / run * math.sin(a), -(r1 - r0) / run)))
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
places = [p - Vector((FOOT.x, FOOT.y, 0)) for p in places]
scale = max(max(abs(c) for c in p) for p in places)
print("BUST", len(places), "points", len(corners), "faces", "high", max(p.z for p in places), "shade", min(shade), max(shade))
assert len(places) < 65536
assert all(n.length > 0.9 for n in normals)
with open(OUT, "wb") as f:
    f.write(b"BUST" + struct.pack("<IIf", len(places), len(corners) * 3, scale))
    for p, n, s in zip(places, normals, shade):
        f.write(struct.pack("<3h3bB", *(round(c / scale * 32767) for c in p), *(round(c * 127) for c in n), round(min(s, 1) * 255)))
    f.write(np.array(corners, dtype="<u2").tobytes())

if PREVIEW:
    for thing in list(scene.collection.objects):
        scene.collection.objects.unlink(thing)
    shown = add("shown", places, corners)
    shown.data.normals_split_custom_set_from_vertices([tuple(n) for n in normals])
    m = bpy.data.materials.new("marble")
    m.use_nodes = True
    q = m.node_tree.nodes["Principled BSDF"].inputs
    q["Base Color"].default_value, q["Roughness"].default_value = (0.82, 0.80, 0.78, 1), 0.45
    shown.data.materials.append(m)
    for p in shown.data.polygons:
        p.use_smooth = True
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
    for name, turn in (("f", 0), ("q", 30), ("s", 60), ("b", 180)):
        a = math.radians(turn)
        way = Vector((math.sin(a), -math.cos(a), 0.04))
        seen.location = mid + way * 3
        seen.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"{PREVIEW}-{name}.png"
        bpy.ops.render.render(write_still=True)
    a = math.radians(55)
    way = Vector((math.sin(a), -math.cos(a), 0))
    view.ortho_scale = 0.11
    seen.location = FACE - Vector((FOOT.x, FOOT.y, 0.025)) + way
    seen.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
    lit.location = seen.location + Vector((-0.9, -0.3, 0.3))
    lit.rotation_euler = (seen.location - way - lit.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = f"{PREVIEW}-e.png"
    bpy.ops.render.render(write_still=True)
