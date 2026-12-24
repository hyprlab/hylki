"""The skies: fair-weather clouds in the blue for Bliss (KIND=noon), and the
sunset of Vacation (KIND=sunset). The clouds are volumes."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import bpy
from common import *

args = arguments()
W, H = (int(v) for v in args.get("SIZE", "2560x1440").split("x"))
scene = start(W, H, int(args.get("SAMPLES", 192)), False)
scene.view_settings.exposure = float(args.get("EXPOSURE", -1.95))
scene.cycles.volume_bounces = 24
scene.cycles.max_bounces = 26
scene.cycles.adaptive_threshold = 0.03
UP, RIGHT = 4.2, 24.0  # the evening sun; room.rs has it too


def evening(scene):
    """A sky painted by hand, from the gold on the horizon to the blue
    overhead, warmer toward the sun, and the sun's light on the clouds."""
    world = bpy.data.worlds.new("evening")
    scene.world = world
    world.use_nodes = True
    n = Nodes(world.node_tree)
    way = n.add("ShaderNodeTexCoord", out=0)
    up = n.add("ShaderNodeSeparateXYZ", {0: way}, out=2)
    a, b = math.radians(UP), math.radians(RIGHT)
    sun = (math.sin(b) * math.cos(a), math.cos(b) * math.cos(a), math.sin(a))
    near = n.add("ShaderNodeVectorMath", {0: way, 1: sun}, out=1, operation="DOT_PRODUCT")
    warm = n.ramp(up, (0.0, (1.00, 0.36, 0.085)), (0.055, (0.98, 0.27, 0.10)), (0.12, (0.74, 0.18, 0.17)),
                  (0.20, (0.36, 0.14, 0.25)), (0.34, (0.13, 0.115, 0.28)), (0.8, (0.045, 0.065, 0.20)))
    cool = n.ramp(up, (0.0, (0.78, 0.25, 0.16)), (0.055, (0.62, 0.19, 0.20)), (0.12, (0.36, 0.145, 0.26)),
                  (0.20, (0.17, 0.12, 0.29)), (0.34, (0.075, 0.095, 0.27)), (0.8, (0.030, 0.055, 0.19)))
    color = n.mix(n.ramp(near, (0.70, (0, 0, 0)), (1.0, (1, 1, 1))), cool, warm)
    glow = n.math("POWER", n.math("MAXIMUM", near, 0.0), 130.0)
    close = n.math("POWER", n.math("MAXIMUM", near, 0.0), 1500.0)
    color = n.add("ShaderNodeMix", {0: glow, 6: color, 7: (1.0, 0.52, 0.13, 1)}, out=2, data_type="RGBA")
    color = n.add("ShaderNodeMix", {0: n.math("MULTIPLY", close, 0.8), 6: color, 7: (1.0, 0.82, 0.42, 1)}, out=2, data_type="RGBA")
    n.add("ShaderNodeOutputWorld", {0: n.add("ShaderNodeBackground", {0: color, 1: 1.0})})
    light = bpy.data.lights.new("sun", "SUN")
    light.energy, light.angle, light.color = float(args.get("LIGHT", 7.0)), math.radians(1.5), (1.0, 0.40, 0.14)
    lamp = bpy.data.objects.new("sun", light)
    lamp.rotation_euler = (math.radians(90 - UP + 1.5), 0, math.radians(180 - RIGHT))
    scene.collection.objects.link(lamp)
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"


SUNSET = args.get("KIND", "noon") == "sunset"
if SUNSET:
    scene.view_settings.exposure = float(args.get("EXPOSURE", 0.0))
    camera(scene, (0, 0, 5.6), -5.0, 62.0)
    evening(scene)
else:
    camera(scene, (0, 0, 2.0), 7.4, 62.0)
    sky_light(scene, 27.0, 48.0, 0.30, sun_intensity=0.9, sun_size=math.radians(0.9),
              air_density=1.0, aerosol_density=0.35, ozone_density=1.6)

BASE, TOP, REACH = (2600.0, 3500.0, 70000.0) if SUNSET else (1100.0, 2100.0, 15000.0)
bpy.ops.mesh.primitive_cube_add(size=1, location=(0, REACH / 2 - 1500, (BASE + TOP) / 2))
box = bpy.context.object
box.scale = (REACH * 1.6, REACH, TOP - BASE)
bpy.ops.object.transform_apply(scale=True, location=True)
mat, n = material("clouds")
where = n.add("ShaderNodeNewGeometry")
high = n.math("DIVIDE", n.math("SUBTRACT", n.add("ShaderNodeSeparateXYZ", {0: where}, out=2), BASE), TOP - BASE)
seed = float(args.get("SEED", 0.0))
moved = n.scaled(where, (0.34, 0.62, 1) if SUNSET else (1, 1, 1), (seed * 3777.0, seed * 1234.0, 0))
# Where there are clouds at all, how they heap, and their ragged edges.
fields = n.noise(moved, 0.00021, 2, 0.5)
heaps = n.noise(n.scaled(moved, (1, 1, 1.25)), 0.00105, 4, 0.52)
rags = n.noise(moved, 0.0052, 7, 0.62)
sum_ = n.math("ADD", n.math("MULTIPLY", heaps, 0.72), n.math("MULTIPLY", fields, 0.62))
sum_ = n.math("ADD", sum_, n.math("MULTIPLY", n.math("SUBTRACT", rags, 0.5), 0.34))
# Flat below, round above.
shape = n.ramp(high, (0.0, (0, 0, 0)), (0.05, (1, 1, 1)), (0.30, (0.80, 0.80, 0.80)), (1.0, (0.0, 0.0, 0.0)))
cover = float(args.get("COVER", 0.80))
body = n.math("SUBTRACT", sum_, n.math("SUBTRACT", cover + 0.20, n.math("MULTIPLY", shape, 0.22)))
thick = n.math("MULTIPLY", n.math("MULTIPLY", body, 9.0, clamp=True), n.math("GREATER_THAN", shape, 0.001))
fog = n.add("ShaderNodeVolumePrincipled", {"Color": (0.995, 0.996, 1.0, 1), "Density": n.math("MULTIPLY", thick, 0.0045 if SUNSET else 0.013), "Anisotropy": 0.35})
n.add("ShaderNodeOutputMaterial", {1: fog})
box.data.materials.append(mat)
render(scene, args.get("OUT", "/tmp/clouds.png"))
