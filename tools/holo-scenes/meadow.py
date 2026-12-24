"""The meadow of the Bliss theme: hills of grass, and mountains far off.
Rendered without its sky, which lies on a plate of its own."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import bpy
import numpy as np
from common import *

args = arguments()
W, H = (int(v) for v in args.get("SIZE", "2880x1620").split("x"))
OUT = args.get("OUT", "/tmp/meadow.png")
rng = np.random.default_rng(7)
scene = start(W, H, int(args.get("SAMPLES", 256)), True)
scene.view_settings.exposure = float(args.get("EXPOSURE", -1.95))
EYE = np.array([0.0, 0.0, 0.0])
HFOV, PITCH = 62.0, 7.4
SUN = (27.0, 48.0)  # up, and to the right of the way it looks


def bump(x, y, cx, cy, sx, sy, high, turn=0.0):
    c, s = math.cos(turn), math.sin(turn)
    u, v = (x - cx) * c + (y - cy) * s, -(x - cx) * s + (y - cy) * c
    return high * np.exp(-((u / sx) ** 2) - (v / sy) ** 2)


def land(x, y):
    # The long swell that climbs to the right, the one behind it to the
    # left, and the hollow between.
    z = bump(x, y, 74, 112, 84, 50, 27.0, 0.30)
    z += bump(x, y, -128, 200, 104, 60, 34.0, -0.20)
    z += bump(x, y, -40, 58, 34, 20, 5.0, 0.35)
    z += bump(x, y, 40, 420, 260, 120, 32.0, 0.05)
    z -= bump(x, y, -14, 128, 52, 60, 10.0)
    # Folds in the near slope, for the low light to draw.
    z += bump(x, y, 17, 34, 20, 8, 2.1, 0.30) + bump(x, y, -16, 25, 15, 6, 1.5, -0.35)
    z += bump(x, y, 52, 64, 40, 11, 4.2, 0.42) - bump(x, y, 2, 44, 30, 9, 2.6, 0.12)
    z += 0.55 * np.sin(x * 0.061 + 1.0) * np.cos(y * 0.047) + 0.16 * np.sin(x * 0.21 + y * 0.13)
    return z


EYE[2] = float(land(np.array(0.0), np.array(0.0))) + 2.1
camera(scene, EYE, PITCH, HFOV)
if args.get("PART") == "far":
    # How far the ground is, for the light and the wind that move over it:
    # 0 at two meters, 1 at 2000 and beyond.
    way = sight(1600, 900, EYE, PITCH, HFOV)
    t = np.full(way.shape[0] * way.shape[1], 0.5)
    left, along = np.arange(len(t)), way.reshape(-1, 3)
    for _ in range(700):
        at = EYE + along[left] * t[left, None]
        # The tips of the grass are what stands out on a crest.
        above = at[:, 2] - land(at[:, 0], at[:, 1]) - 0.22 * np.clip(t[left] / 20, 0.1, 1)
        on = (above > 0.01) & (t[left] < 2000)
        left = left[on]
        t[left] += np.maximum(above[on] * 0.5, 0.0015 * t[left])
    t = t.reshape(way.shape[:2])
    save_gray(OUT, np.log(np.clip(t, 2, 2000) / 2) / math.log(1000))
    sys.exit()

sky_light(scene, SUN[0], SUN[1], 0.30, sun_intensity=0.9, sun_size=math.radians(0.9), air_density=1.0, aerosol_density=0.7, ozone_density=1.4)

# --- the ground
mat, n = material("ground")
where = n.add("ShaderNodeNewGeometry")
patches = n.noise(where, 0.035, 5, 0.55)
fine = n.noise(where, 1.6, 8, 0.7)
base = n.ramp(patches, (0.30, (0.050, 0.150, 0.012)), (0.52, (0.095, 0.235, 0.016)), (0.72, (0.180, 0.300, 0.028)))
color = n.mix(n.math("MULTIPLY", fine, 0.55), base, (0.035, 0.105, 0.010, 1))
shader = n.add("ShaderNodeBsdfPrincipled", {"Base Color": color, "Roughness": 0.9, "Sheen Weight": 0.35, "Sheen Roughness": 0.6, "Sheen Tint": (0.6, 0.9, 0.25, 1), "Specular IOR Level": 0.1})
n.add("ShaderNodeOutputMaterial", {0: shader})
near = np.concatenate([np.linspace(-420, -60, 160), np.linspace(-59, 59, 240), np.linspace(60, 420, 160)])
deep = np.concatenate([np.linspace(-6, 60, 180), np.linspace(61, 620, 320)])
put(scene, "ground", grid("ground", near, deep, land), mat)


# --- the grass
def blades(name, count, spread, high, wide, bend, stuff):
    points, faces = [], []
    for _ in range(count):
        r, a = spread * math.sqrt(rng.random()), rng.random() * math.tau
        root = np.array([r * math.cos(a), r * math.sin(a), -0.02])
        tall = high * rng.uniform(0.55, 1.15)
        lean = rng.random() * math.tau
        out = np.array([math.cos(lean), math.sin(lean), 0.0])
        side = np.array([-out[1], out[0], 0.0]) * wide * rng.uniform(0.7, 1.2)
        curve = bend * rng.uniform(0.3, 1.3) * tall
        first = len(points)
        steps = 4
        for i in range(steps):
            t = i / steps
            at = root + out * curve * t * t + np.array([0, 0, tall * (t - 0.18 * t * t)])
            slim = 1.0 - 0.75 * t ** 1.6
            points += [at - side * slim, at + side * slim]
        points.append(root + out * curve + np.array([0, 0, tall * 0.82]))
        for i in range(steps - 1):
            a0 = first + 2 * i
            faces.append((a0, a0 + 1, a0 + 3, a0 + 2))
        faces.append((first + 2 * steps - 2, first + 2 * steps - 1, first + 2 * steps))
    return put(scene, name, surface(name, points, faces), stuff)


def leaf(name, young, old, dry):
    mat, n = material(name)
    info = n.add("ShaderNodeObjectInfo", out=5)
    where = n.add("ShaderNodeNewGeometry")
    # Broad drifts of lighter and darker grass, as the ground has them.
    drift = n.noise(where, 0.035, 5, 0.55)
    tone = n.math("ADD", n.math("MULTIPLY", drift, 1.35), n.math("MULTIPLY", info, 0.30))
    color = n.ramp(tone, (0.42, (*old, 1)), (0.78, (*young, 1)), (1.05, (*dry, 1)))
    face = n.add("ShaderNodeBsdfPrincipled", {"Base Color": color, "Roughness": 0.55, "Specular IOR Level": 0.18})
    through = n.add("ShaderNodeBsdfTranslucent", {0: n.mix(0.35, color, (0.42, 0.62, 0.05, 1))})
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {0: 0.46, 1: face, 2: through})})
    return mat


grass = leaf("grass", (0.150, 0.330, 0.022), (0.034, 0.135, 0.012), (0.400, 0.430, 0.060))
close = [blades(f"close{i}", 26, 0.085, 0.17, 0.0021, 0.55, grass) for i in range(10)]
middle = [blades(f"middle{i}", 40, 0.24, 0.20, 0.0052, 0.55, grass) for i in range(8)]
remote = [blades(f"remote{i}", 46, 0.80, 0.30, 0.016, 0.50, grass) for i in range(8)]


def strewn(per_meter, close_to, far_to, margin=1.12):
    """Points in what the camera sees, between two distances."""
    half = math.tan(math.radians(HFOV / 2)) * margin
    area = half * (far_to ** 2 - close_to ** 2)
    count = int(area * per_meter)
    d = np.sqrt(rng.uniform(close_to ** 2, far_to ** 2, count))
    x = rng.uniform(-half, half, count) * d
    return np.stack([x, d, land(x, d)], -1)


def lay(name, points, sizes, things):
    turns = np.stack([rng.normal(0, 0.10, len(points)), rng.normal(0, 0.10, len(points)), rng.uniform(0, math.tau, len(points))], -1)
    scatter(scene, name, points, turns, sizes, things)


more = float(args.get("GRASS", 1.0))
p = strewn(230 * more, 0.6, 15)
lay("near", p, rng.uniform(0.65, 1.25, len(p)), close)
p = strewn(42 * more, 13, 52)
lay("mid", p, rng.uniform(0.7, 1.25, len(p)), middle)
p = strewn(6.5 * more, 48, 330)
lay("far", p, rng.uniform(0.65, 1.2, len(p)), remote)

# --- flowers, few and small
def flower(name, petals, reach, color, heart):
    mat, n = material(name)
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {
        0: 0.35, 1: n.add("ShaderNodeBsdfPrincipled", {"Base Color": color, "Roughness": 0.6}),
        2: n.add("ShaderNodeBsdfTranslucent", {0: color})})})
    core, n = material(name + "-heart")
    n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeBsdfPrincipled", {"Base Color": heart, "Roughness": 0.7})})
    points, faces, marks = [], [], []
    for i in range(petals):
        a = math.tau * i / petals
        w = math.pi / petals * 0.92
        f = len(points)
        for r, s, z in ((0.25, 0.5, 0), (0.7, 1.0, 0.10), (1.0, 0.45, 0.06)):
            for k in (-1, 1):
                b = a + k * w * s
                points.append((reach * r * math.cos(b), reach * r * math.sin(b), 0.19 + reach * z))
        faces += [(f, f + 1, f + 3, f + 2), (f + 2, f + 3, f + 5, f + 4)]
        marks += [0, 0]
    f = len(points)
    points.append((0, 0, 0.19 + reach * 0.22))
    for i in range(8):
        a = math.tau * i / 8
        points.append((reach * 0.32 * math.cos(a), reach * 0.32 * math.sin(a), 0.19 + reach * 0.05))
    for i in range(8):
        faces.append((f, f + 1 + i, f + 1 + (i + 1) % 8))
        marks.append(1)
    mesh = surface(name, points, faces)
    thing = put(scene, name, mesh, mat, core)
    mesh.polygons.foreach_set("material_index", marks)
    return thing


daisy = flower("daisy", 12, 0.024, (0.86, 0.86, 0.82, 1), (0.75, 0.42, 0.02, 1))
cup = flower("cup", 6, 0.019, (0.90, 0.62, 0.02, 1), (0.70, 0.36, 0.01, 1))
p = strewn(26.0, 1.6, 42)
# In drifts, not evenly.
keep = (np.sin(p[:, 0] * 0.55 + 2.0) * np.cos(p[:, 1] * 0.42 + p[:, 0] * 0.2) + rng.normal(0, 0.40, len(p))) > 0.55
p = p[keep]
lay("flowers", p, rng.uniform(0.75, 1.3, len(p)), [daisy, cup, daisy])

# --- mountains, blue with the air between
mat, n = material("mountains")
where = n.add("ShaderNodeNewGeometry")
high = n.add("ShaderNodeSeparateXYZ", {0: where}, out=2)
rock = n.ramp(n.noise(where, 0.0016, 9, 0.62), (0.40, (0.030, 0.062, 0.022)), (0.62, (0.085, 0.105, 0.055)))
lit = n.add("ShaderNodeBsdfDiffuse", {0: rock})
far = n.add("ShaderNodeCameraData", out=2)
air = n.math("SUBTRACT", 1.0, n.math("POWER", 2.718, n.math("DIVIDE", far, -5200.0)))
haze = n.add("ShaderNodeEmission", {0: (0.30, 0.50, 0.86, 1), 1: 3.6})
n.add("ShaderNodeOutputMaterial", {0: n.add("ShaderNodeMixShader", {0: air, 1: lit, 2: haze})})


def ridge(x, y, seed, high, ragged):
    r = np.random.default_rng(seed)
    z = np.zeros_like(x)
    total, size, amount = 0.0, 1.0 / ragged, 1.0
    for _ in range(9):
        a, b, c = r.uniform(0, math.tau), r.uniform(0, 1000), r.uniform(0, 1000)
        u = x * math.cos(a) + y * math.sin(a)
        v = -x * math.sin(a) + y * math.cos(a)
        z += amount * (1 - np.abs(np.sin(u * size + b + 0.8 * np.sin(v * size * 0.7 + c))))
        total += amount
        size *= 1.93
        amount *= 0.50
    return high * (z / total)


for i, (from_y, to_y, high, ragged, seed) in enumerate(((2600, 4300, 520, 900, 5), (5200, 8600, 1500, 1500, 11))):
    xs, ys = np.linspace(-to_y * 0.9, to_y * 0.9, 1400), np.linspace(from_y, to_y, 260)

    def shape(x, y, from_y=from_y, to_y=to_y, high=high, ragged=ragged, seed=seed):
        across = np.sin(np.clip((y - from_y) / (to_y - from_y), 0, 1) * math.pi) ** 0.8
        lower = 0.55 + 0.45 * np.cos(x / to_y * 2.3 + 1.0)
        return ridge(x, y, seed, high, ragged) * across * lower - 60

    put(scene, f"mountains{i}", grid(f"mountains{i}", xs, ys, shape), mat)

if args.get("SAVE"):
    bpy.ops.wm.save_as_mainfile(filepath=args["SAVE"])
render(scene, OUT)
