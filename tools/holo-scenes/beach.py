"""The lagoon of the Vacation theme: sand, palms, headlands, and the reef on
the bottom. The water itself is not here: the shader draws it, live, between
the bottom (PART=bottom) and what stands out of it (PART=land)."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import bpy
import numpy as np
from common import *

args = arguments()
PART = args.get("PART", "land")
W, H = (int(v) for v in args.get("SIZE", "2560x1440").split("x"))
OUT = args.get("OUT", f"/tmp/beach-{PART}.png")
rng = np.random.default_rng(21)
scene = start(W, H, int(args.get("SAMPLES", 200)), True)
scene.view_settings.exposure = float(args.get("EXPOSURE", -0.75 if PART == "bottom" else -1.35))
if PART == "bottom":
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
# The shader looks at the water with the same eye: room.rs has these too.
EYE, HFOV, PITCH = (0.0, 0.0, 5.6), 62.0, -5.0
SUN = (6.0, 23.0)  # up, and to the right of the way it looks
camera(scene, EYE, PITCH, HFOV)


def waves(x, y, seed, size, octaves=5, fall=0.5):
    """Smooth noise from sines, about -1 to 1."""
    r = np.random.default_rng(seed)
    z, total, amount = np.zeros_like(x), 0.0, 1.0
    for _ in range(octaves):
        a, b, c = r.uniform(0, math.tau), r.uniform(0, math.tau), r.uniform(0, math.tau)
        u, v = x * math.cos(a) + y * math.sin(a), -x * math.sin(a) + y * math.cos(a)
        z += amount * np.sin(u * size + b + 1.3 * np.sin(v * size * 0.63 + c)) * np.cos(v * size * 0.81 + b)
        total += amount
        size *= 1.97
        amount *= fall
    return z / total


def shore(y):
    """How far to the left the sand reaches at distance y."""
    return 1.2 - 0.40 * y + 3.4 * np.sin(y * 0.052 + 0.2) - 6.0 * np.exp(-(((y - 62) / 16) ** 2)) + 16 * np.exp(-(((y - 118) / 22) ** 2))


def bed(x, y):
    # Out from the shore: a gentle beach, a turquoise shelf, then the edge.
    out = (x - shore(y)) * 0.86
    dry = 1.9 * (1 - np.exp(np.minimum(out, 0) / 9.0)) + 0.035 * np.minimum(-out, 60) * (out < 0)
    wet = -2.0 * (1 - np.exp(-np.maximum(out, 0) / 10.5)) - 0.012 * np.clip(out - 16, 0, 60)
    z = np.where(out < 0, dry, wet)
    z += 0.05 * waves(x, y, 4, 0.5) * np.clip(np.abs(out) / 4, 0, 1)
    z -= 5.0 * np.clip((y - 105) / 160, 0, 1)
    return z


if PART == "height":
    # How high the bed lies where each pixel meets the water's plane: a half
    # is the waterline, and the shore gets most of the steps.
    way = sight(1280, 720, EYE, PITCH, HFOV)
    down = np.minimum(way[..., 2], -1e-4)
    t = -EYE[2] / down
    at = np.array(EYE) + way * t[..., None]
    z = np.where(way[..., 2] < -1e-3, bed(at[..., 0], np.clip(at[..., 1], 0, 3000)), -8.0)
    save_gray(OUT, 0.5 + 0.5 * np.sign(z) * np.sqrt(np.clip(np.abs(z) / 8.0, 0, 1)))
    sys.exit()

if PART == "bottom":
    # Even light from above, as water spreads it; the shader adds the rest.
    world = bpy.data.worlds.new("under")
    scene.world = world
    world.use_nodes = True
    n = Nodes(world.node_tree)
    n.add("ShaderNodeOutputWorld", {0: n.add("ShaderNodeBackground", {0: (0.80, 0.95, 1.0, 1), 1: 0.85})})
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle, sun.color = 2.6, math.radians(8), (1.0, 0.95, 0.86)
    lamp = bpy.data.objects.new("sun", sun)
    lamp.rotation_euler = (math.radians(38), math.radians(18), 0)
    scene.collection.objects.link(lamp)
else:
    sky_light(scene, SUN[0], SUN[1], 0.55, sun_intensity=0.55, sun_size=math.radians(1.6), air_density=1.35, aerosol_density=2.2, ozone_density=1.6)
    # The bright west behind it lights everything a little from the front too.
    fill = bpy.data.lights.new("fill", "SUN")
    fill.energy, fill.angle, fill.color = 0.8, math.radians(70), (1.0, 0.72, 0.58)
    lamp = bpy.data.objects.new("fill", fill)
    lamp.rotation_euler = (math.radians(52), 0, math.radians(-150))
    scene.collection.objects.link(lamp)

# --- sand
mat, n = material("sand")
where = n.add("ShaderNodeNewGeometry")
high = n.add("ShaderNodeSeparateXYZ", {0: where}, out=2)
grain = n.noise(where, 26.0, 8, 0.75)
soft = n.noise(where, 0.55, 5, 0.55)
dry = n.ramp(grain, (0.30, (0.56, 0.42, 0.27)), (0.70, (0.80, 0.66, 0.47)))
damp = n.ramp(grain, (0.30, (0.30, 0.205, 0.125)), (0.70, (0.40, 0.285, 0.18)))
edge = n.math("ADD", high, n.math("MULTIPLY", n.math("SUBTRACT", soft, 0.5), 0.16))
dried = n.ramp(edge, (0.10, (0, 0, 0)), (0.24, (1, 1, 1)))
color = n.mix(dried, damp, dry)
if PART == "bottom":
    color = n.ramp(n.noise(where, 9.0, 8, 0.7), (0.30, (0.66, 0.60, 0.48)), (0.70, (0.86, 0.81, 0.68)))
ripples = n.add("ShaderNodeTexWave", {"Vector": where, "Scale": 1.5, "Distortion": 7.0, "Detail": 3.0, "Detail Scale": 0.8})
bumps = n.math("ADD", n.math("MULTIPLY", n.noise(where, 3.2, 9, 0.66), 0.13 if PART != "bottom" else 0.05), n.math("MULTIPLY", ripples, 0.012 if PART != "bottom" else 0.05))
shape = n.add("ShaderNodeBump", {"Strength": 0.75, "Distance": 1.0, "Height": bumps})
shiny = n.math("SUBTRACT", 0.92, n.math("MULTIPLY", n.math("SUBTRACT", 1.0, dried), 0.62))
n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfPrincipled", {"Base Color": color, "Roughness": shiny if PART != "bottom" else 0.95, "Normal": shape})})
xs = np.concatenate([np.linspace(-260, -40, 180), np.linspace(-39.6, 60, 420), np.linspace(61, 330, 160)])
ys = np.concatenate([np.linspace(-3, 40, 340), np.linspace(40.4, 330, 420)])
ground = put(scene, "sand", grid("sand", xs, ys, bed), mat)


def above(thing):
    """Take away what lies under water: the shader shows it there."""
    mesh = thing.data
    import bmesh
    b = bmesh.new()
    b.from_mesh(mesh)
    bmesh.ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=(0, 0, 0.0), plane_no=(0, 0, 1), clear_inner=True)
    b.to_mesh(mesh)
    b.free()


# --- the reef
def coral_material(name, *stops, glow=0.0):
    mat, n = material(name)
    info = n.add("ShaderNodeObjectInfo", out=5)
    where = n.add("ShaderNodeNewGeometry")
    tone = n.math("ADD", n.math("MULTIPLY", info, 0.80), n.math("MULTIPLY", n.noise(where, 5.0, 8, 0.75), 0.42))
    face = n.add("ShaderNodeBsdfPrincipled", {"Base Color": n.ramp(tone, *stops), "Roughness": 0.8, "Subsurface Weight": 0.25, "Subsurface Radius": (0.05, 0.03, 0.02),
        "Normal": n.add("ShaderNodeBump", {"Strength": 0.9, "Distance": 0.06, "Height": n.noise(where, 9.0, 8, 0.75)})})
    n.add("ShaderNodeOutputMaterial", {0: face})
    return mat


def tube(points, faces, path, radii, sides=6):
    first = len(points)
    for i, (at, r) in enumerate(zip(path, radii)):
        ahead = path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]
        ahead = ahead / (np.linalg.norm(ahead) + 1e-9)
        side = np.cross(ahead, [0.3, 0.2, 0.93])
        side /= np.linalg.norm(side) + 1e-9
        other = np.cross(ahead, side)
        for k in range(sides):
            a = math.tau * k / sides
            points.append(at + r * (math.cos(a) * side + math.sin(a) * other))
    for i in range(len(path) - 1):
        for k in range(sides):
            a, b = first + i * sides + k, first + i * sides + (k + 1) % sides
            faces.append((a, b, b + sides, a + sides))
    points.append(path[-1] + (path[-1] - path[-2]) * 0.35)
    for k in range(sides):
        faces.append((first + (len(path) - 1) * sides + k, first + (len(path) - 1) * sides + (k + 1) % sides, len(points) - 1))


def staghorn(name, stuff, arms, high, thick, spread):
    points, faces = [], []

    def grow(at, way, length, r, left):
        path = [at]
        for _ in range(3):
            way = way + rng.normal(0, 0.16, 3) + np.array([0, 0, 0.12])
            way /= np.linalg.norm(way)
            path.append(path[-1] + way * length / 3)
        tube(points, faces, path, np.linspace(r, r * 0.66, 4))
        if left:
            for _ in range(rng.integers(2, 4)):
                turn = way + rng.normal(0, 0.62, 3)
                grow(path[rng.integers(2, 4)], turn / np.linalg.norm(turn), length * 0.72, r * 0.70, left - 1)

    for _ in range(arms):
        a = rng.uniform(0, math.tau)
        way = np.array([math.cos(a) * spread, math.sin(a) * spread, 1.0])
        grow(np.array([math.cos(a), math.sin(a), 0]) * 0.08, way / np.linalg.norm(way), high * 0.45, thick, 2)
    return put(scene, name, surface(name, points, faces), stuff)


def boulder(name, stuff, flat, rough, ridged):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=5, radius=0.5)
    thing = bpy.context.object
    thing.name = name
    mesh = thing.data
    co = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    k = rng.integers(0, 1000)
    out = 1 + rough * waves(co[:, 0] * 6, co[:, 1] * 6 + co[:, 2] * 5, k, 1.0, 4)
    if ridged:
        out += 0.035 * np.sin(18 * waves(co[:, 0] * 3 + co[:, 2] * 2, co[:, 1] * 3 - co[:, 2], k + 1, 1.0, 3))
    co = co * out[:, None] * np.array([1, 1, flat])
    co[:, 2] += 0.16
    mesh.vertices.foreach_set("co", co.reshape(-1))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    mesh.materials.append(stuff)
    return home(scene, thing)


def table(name, stuff):
    points, faces = [], []
    tube(points, faces, [np.array([0, 0, -0.1]), np.array([0, 0, 0.12]), np.array([0, 0, 0.27])], [0.10, 0.07, 0.12], 8)
    first, rings, sides = len(points), 7, 40
    edge = 1 + 0.10 * np.sin(np.arange(sides) * 1.7 + rng.uniform(0, 6)) + rng.normal(0, 0.05, sides)
    for r in range(rings):
        for k in range(sides):
            a, d = math.tau * k / sides, 0.62 * (r + 0.5) / rings * edge[k]
            points.append(np.array([d * math.cos(a), d * math.sin(a), 0.27 + 0.13 * (r / rings) ** 2 + rng.normal(0, 0.008)]))
    for r in range(rings - 1):
        for k in range(sides):
            a, b = first + r * sides + k, first + r * sides + (k + 1) % sides
            faces.append((a, b, b + sides, a + sides))
    faces.append(tuple(first + k for k in range(sides)))
    return put(scene, name, surface(name, points, faces), stuff)


def fan(name, stuff):
    points, faces = [], []
    for _ in range(26):
        a, r = rng.uniform(0, math.tau), 0.20 * math.sqrt(rng.random())
        foot = np.array([r * math.cos(a), r * math.sin(a), -0.02])
        path = [foot]
        for i in range(5):
            path.append(path[-1] + np.array([rng.normal(0.02, 0.02), rng.normal(0, 0.02), 0.075]))
        tube(points, faces, path, np.linspace(0.016, 0.009, 6), 5)
    return put(scene, name, surface(name, points, faces), stuff)


if PART == "bottom":
    warm = coral_material("warm", (0.0, (0.86, 0.22, 0.13)), (0.35, (0.95, 0.42, 0.14)), (0.7, (0.92, 0.26, 0.36)), (1.0, (0.98, 0.62, 0.30)))
    cool = coral_material("cool", (0.0, (0.40, 0.16, 0.52)), (0.4, (0.70, 0.26, 0.58)), (0.75, (0.26, 0.30, 0.62)), (1.0, (0.84, 0.48, 0.66)))
    tan = coral_material("tan", (0.0, (0.34, 0.25, 0.10)), (0.5, (0.55, 0.42, 0.16)), (1.0, (0.32, 0.36, 0.14)))
    dark = coral_material("dark", (0.0, (0.10, 0.12, 0.08)), (1.0, (0.24, 0.20, 0.12)))
    kinds = [staghorn("horn0", warm, 8, 0.62, 0.030, 0.9), staghorn("horn3", warm, 11, 0.70, 0.026, 0.8), staghorn("horn4", tan, 12, 0.66, 0.024, 1.2), staghorn("horn5", cool, 10, 0.72, 0.026, 0.9),
             staghorn("horn1", cool, 9, 0.55, 0.028, 1.0), staghorn("horn2", tan, 9, 0.60, 0.032, 1.1),
             boulder("brain0", tan, 0.72, 0.10, True), boulder("brain1", warm, 0.62, 0.14, True), boulder("brain2", cool, 0.70, 0.16, True),
             table("table0", tan), table("table1", cool), table("table2", warm), fan("fan0", cool), fan("fan1", warm)]
    rocks = [boulder(f"rock{i}", dark, 0.55, 0.30, False) for i in range(4)]
    half = math.tan(math.radians(HFOV / 2)) * 1.25

    def reef(count, close_to, far_to, level, seed):
        d = np.sqrt(rng.uniform(close_to ** 2, far_to ** 2, count))
        x = rng.uniform(-half, half, count) * d
        out = (x - shore(d)) * 0.86
        # In patches with lanes of sand between, none near the beach.
        lie = waves(x, d, seed, 0.17, 4) + 0.30 * waves(x, d, seed + 1, 0.75, 3)
        # One where the water is nearest, and seen into the deepest.
        lie += 1.1 * np.exp(-(((x - 12.0) / 4.6) ** 2) - ((d - 21.5) / 2.9) ** 2)
        lie += 0.8 * np.exp(-(((x - 4.5) / 4.0) ** 2) - ((d - 25) / 2.4) ** 2)
        keep = (lie > level) & (out > 5.5)
        x, d, lie = x[keep], d[keep], lie[keep]
        return np.stack([x, d, bed(x, d)], -1), np.clip((lie - level) * 2.2, 0.25, 1.0)

    def lay(name, points, sizes, things, tip=0.18):
        turns = np.stack([rng.normal(0, tip, len(points)), rng.normal(0, tip, len(points)), rng.uniform(0, math.tau, len(points))], -1)
        scatter(scene, name, points, turns, sizes, things)

    p, s = reef(5000, 9.0, 60, 0.02, 8)
    lay("rocks", p, s * rng.uniform(0.7, 1.7, len(p)), rocks)
    p, s = reef(30000, 9.0, 60, 0.05, 8)
    p[:, 2] += 0.10 * s
    lay("coral", p, s * rng.uniform(0.7, 1.7, len(p)), kinds)
    p, s = reef(16000, 55, 150, 0.10, 8)
    lay("coral-far", p, s * rng.uniform(1.4, 3.2, len(p)), kinds + rocks)
else:
    above(ground)
    # --- palms
    bark, n = material("bark")
    where = n.add("ShaderNodeNewGeometry")
    rings = n.add("ShaderNodeTexWave", {"Vector": where, "Scale": 2.6, "Distortion": 1.4, "Detail": 3.0}, bands_direction="Z")
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfPrincipled", {
        "Base Color": n.ramp(rings, (0.0, (0.105, 0.072, 0.048)), (1.0, (0.26, 0.19, 0.13))), "Roughness": 0.9,
        "Normal": n.add("ShaderNodeBump", {"Strength": 0.7, "Distance": 0.05, "Height": rings})})})

    def frond_material(name, one, two):
        mat, n = material(name)
        info = n.add("ShaderNodeObjectInfo", out=5)
        color = n.mix(n.noise(n.add("ShaderNodeNewGeometry"), 1.3, 4, 0.6), (*one, 1), (*two, 1))
        face = n.add("ShaderNodeBsdfPrincipled", {"Base Color": color, "Roughness": 0.36, "Specular IOR Level": 0.4})
        through = n.add("ShaderNodeBsdfTranslucent", {0: n.mix(0.4, color, (0.55, 0.60, 0.05, 1))})
        n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {0: 0.42, 1: face, 2: through})})
        return mat

    green = frond_material("green", (0.045, 0.150, 0.022), (0.110, 0.230, 0.030))
    old = frond_material("old", (0.25, 0.17, 0.05), (0.36, 0.25, 0.08))

    def frond(name, length, droop, stuff):
        """Along +x from the crown: a rib with leaflets hanging off it."""
        points, faces, path = [], [], []
        steps = 46
        for i in range(steps + 1):
            t = i / steps
            path.append(np.array([length * (t - 0.16 * droop * t ** 3), 0.0, length * (0.42 * t - droop * t ** 2.1)]))
        tube(points, faces, path, np.linspace(0.030, 0.005, steps + 1), 5)
        for i in range(3, steps):
            t = i / steps
            for side in (-1, 1):
                tall = length * 0.23 * math.sin(math.pi * min(1.0, 0.16 + 0.84 * t) ** 0.85) ** 0.7 * rng.uniform(0.86, 1.1)
                fall = 0.55 + 0.55 * t + rng.normal(0, 0.10)
                way = np.array([0.55 + 0.25 * t, side * 1.0, -fall])
                way /= np.linalg.norm(way)
                along = path[min(i + 1, steps)] - path[i]
                along = along / np.linalg.norm(along) * 0.024 * (length / 3.4)
                f, last = len(points), 4
                for k in range(last + 1):
                    u = k / last
                    at = path[i] + way * tall * u + np.array([0, 0, -tall * 0.36 * u * u])
                    slim = (1 - u ** 1.7) * (0.45 + 1.5 * min(u * 3, 1)) * 0.75 + 0.04
                    points += [at - along * slim, at + along * slim]
                for k in range(last):
                    a = f + 2 * k
                    faces.append((a, a + 1, a + 3, a + 2))
        return surface(name, points, faces, True), stuff

    def palm(name, at, high, lean, way, count=24, big=3.4):
        foot = np.array([at[0], at[1], float(bed(np.array(at[0]), np.array(at[1]))) - 0.3])
        path = []
        for i in range(17):
            t = i / 16
            off = lean * high * (0.25 * t + 0.75 * t ** 2.0) * (1 - 0.22 * t)
            path.append(foot + np.array([math.cos(way) * off, math.sin(way) * off, high * (t - 0.06 * lean * t * t)]))
        points, faces = [], []
        radii = [0.13 + 0.14 * math.exp(-i * 1.1) + 0.012 * (i % 2) for i in range(17)]
        tube(points, faces, path, radii, 14)
        put(scene, name, surface(name, points, faces), bark)
        top = path[-1]
        for i in range(count):
            a = i * 2.39996 + rng.normal(0, 0.12)
            t = i / count
            mesh, stuff = frond(f"{name}-{i}", big * rng.uniform(0.86, 1.1), rng.uniform(0.40, 0.62) + 0.30 * t, old if t > 0.90 else green)
            leaf = put(scene, f"{name}-{i}", mesh, stuff)
            leaf.location = top
            leaf.rotation_euler = (rng.normal(0, 0.22), -(0.95 - 1.55 * t) * 0.72, a)
        nut, n = material(name + "-nut")
        n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfPrincipled", {"Base Color": (0.16, 0.13, 0.03, 1), "Roughness": 0.5})})
        for i in range(6):
            bpy.ops.mesh.primitive_uv_sphere_add(radius=0.12, segments=16, ring_count=10, location=top + np.array([0.2 * math.cos(i * 1.05), 0.2 * math.sin(i * 1.05), -0.20]))
            bpy.context.object.data.materials.append(nut)
            bpy.ops.object.shade_smooth()

    palm("palm0", (-11.6, 17.5), 7.6, 0.42, 0.25, big=3.4)
    palm("palm1", (-14.6, 21.5), 10.0, 0.20, 0.5, big=3.4)
    palm("palm2", (-17.0, 30.0), 9.2, 0.44, 0.05)
    palm("palm3", (-24.5, 38.0), 11.0, 0.20, -0.3)
    palm("palm4", (-25.0, 47.0), 9.6, 0.42, 0.2)
    for i in range(16):
        y = 58 + i * 8.5 + rng.uniform(-3, 3)
        palm(f"far{i}", (float(shore(np.array(y))) - rng.uniform(5, 26), y), rng.uniform(8, 12), rng.uniform(0.15, 0.5), rng.uniform(-0.6, 0.8), 18)

    # --- the green behind the beach
    shrubs = []
    for k in range(4):
        points, faces = [], []
        for _ in range(1500):
            v = rng.normal(0, 1, 3)
            v /= np.linalg.norm(v)
            at = v * rng.uniform(0.62, 1.0) * np.array([1, 1, 0.72]) + np.array([0, 0, 0.4])
            side = np.cross(v, rng.normal(0, 1, 3))
            side /= np.linalg.norm(side)
            up = np.cross(side, v)
            tall, wide = rng.uniform(0.10, 0.22), rng.uniform(0.014, 0.028)
            f = len(points)
            points += [at, at + up * tall * 0.5 + side * wide + v * 0.05, at + up * tall, at + up * tall * 0.5 - side * wide + v * 0.05]
            faces.append((f, f + 1, f + 2, f + 3))
        shrubs.append(put(scene, f"shrub{k}", surface(f"shrub{k}", points, faces), green))
    y = rng.uniform(24, 230, 2600)
    x = shore(y) - 7.5 - rng.gamma(2.0, 6.0, len(y)) - 0.02 * y
    p = np.stack([x, y, bed(x, y)], -1)
    turns = np.stack([np.zeros(len(p)), np.zeros(len(p)), rng.uniform(0, math.tau, len(p))], -1)
    scatter(scene, "shrubs", p, turns, rng.uniform(0.7, 2.1, len(p)) * (1 + y / 160), shrubs)

    # --- headlands across the water
    mat, n = material("headland")
    where = n.add("ShaderNodeNewGeometry")
    trees = n.ramp(n.noise(where, 0.05, 9, 0.7), (0.35, (0.014, 0.034, 0.012)), (0.68, (0.055, 0.085, 0.028)))
    far = n.add("ShaderNodeCameraData", out=2)
    air = n.math("SUBTRACT", 1.0, n.math("POWER", 2.718, n.math("DIVIDE", far, -2600.0)))
    haze = n.add("ShaderNodeEmission", {0: (0.86, 0.46, 0.42, 1), 1: float(args.get("HAZE", 0.95))})
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {0: air, 1: n.add("ShaderNodeBsdfDiffuse", {0: trees}), 2: haze})})
    for i, (cx, cy, wide, deep, high) in enumerate(((-640, 1300, 430, 200, 120), (-420, 2300, 620, 260, 190), (1950, 3000, 520, 240, 170))):
        xs, ys = np.linspace(cx - wide * 1.7, cx + wide * 1.7, 700), np.linspace(cy - deep * 1.6, cy + deep * 1.6, 200)

        def rise(x, y, cx=cx, cy=cy, wide=wide, deep=deep, high=high, i=i):
            r = np.sqrt(((x - cx) / wide) ** 2 + ((y - cy) / deep) ** 2)
            z = np.clip(1 - r * r, -0.2, 1) * (1 + 0.55 * waves(x, y, 40 + i, 0.009, 6, 0.55))
            return high * z + 2.0 * waves(x, y, 50 + i, 0.09, 4) - 14

        above(put(scene, f"headland{i}", grid(f"headland{i}", xs, ys, rise), mat))

if PART == "sway":
    # How much of the wind each thing takes: the palms more, the higher up.
    for mat in bpy.data.materials:
        n = Nodes(mat.node_tree)
        value = 0.0
        if mat.name.split(".")[0] in ("green", "old", "bark") or mat.name.endswith("-nut"):
            value = n.math("DIVIDE", n.math("SUBTRACT", n.add("ShaderNodeSeparateXYZ", {0: n.add("ShaderNodeNewGeometry")}, out=2), 1.6), 11.0, clamp=True)
        n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeEmission", {0: (1, 1, 1, 1), 1: value})})
    scene.view_settings.view_transform = "Raw"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.0
    scene.cycles.use_denoising = False

if args.get("SAVE"):
    bpy.ops.wm.save_as_mainfile(filepath=args["SAVE"])
render(scene, OUT)
