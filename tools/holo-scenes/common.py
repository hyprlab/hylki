"""What the scenes of Holo Mode share: the renderer, the camera, and small
helpers for building meshes and materials."""

import math
import sys

import bpy
import numpy as np


def arguments():
    """NAME=value pairs from after the `--` of the command line."""
    given = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    return dict(pair.split("=", 1) for pair in given)


def start(width, height, samples, alpha):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    bpy.ops.preferences.addon_enable(module="cycles")
    cycles = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("HIP", "OPTIX", "CUDA", "ONEAPI", "METAL"):
        try:
            cycles.compute_device_type = kind
        except TypeError:
            continue
        cycles.get_devices()
        cards = [d for d in cycles.devices if d.type == kind]
        if cards:
            for device in cycles.devices:
                device.use = device.type == kind
            scene.cycles.device = "GPU"
            break
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.012
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.cycles.max_bounces = 10
    scene.cycles.transparent_max_bounces = 24
    scene.cycles.seed = 3
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.film_transparent = alpha
    scene.render.use_persistent_data = False
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    return scene


def camera(scene, at, pitch, hfov, yaw=0.0):
    """A camera at `at` that looks along +y, turned by `yaw` and raised by
    `pitch` degrees, `hfov` degrees wide."""
    data = bpy.data.cameras.new("camera")
    data.angle = math.radians(hfov)
    data.clip_end = 100000
    data.clip_start = 0.05
    eye = bpy.data.objects.new("camera", data)
    eye.location = at
    eye.rotation_euler = (math.radians(90 + pitch), 0, math.radians(-yaw))
    scene.collection.objects.link(eye)
    scene.camera = eye
    return eye


def home(scene, thing):
    """`thing` in the scene's own collection and in no other."""
    for held in list(thing.users_collection):
        held.objects.unlink(thing)
    scene.collection.objects.link(thing)
    return thing


def put(scene, name, mesh, *materials):
    for material in materials:
        mesh.materials.append(material)
    thing = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(thing)
    return thing


def surface(name, points, faces, smooth=True):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(p) for p in points], [], [tuple(f) for f in faces])
    if smooth:
        mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    mesh.update()
    return mesh


def grid(name, xs, ys, height):
    """A mesh over xs by ys, as high as `height(x, y)` says."""
    x, y = np.meshgrid(xs, ys)
    z = height(x, y)
    points = np.stack([x, y, z], -1).reshape(-1, 3)
    w, h = len(xs), len(ys)
    i = np.arange((h - 1) * w).reshape(h - 1, w)[:, :-1].reshape(-1)
    faces = np.stack([i, i + 1, i + w + 1, i + w], -1)
    mesh = bpy.data.meshes.new(name)
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", points.astype(np.float32).reshape(-1))
    mesh.loops.add(len(faces) * 4)
    mesh.loops.foreach_set("vertex_index", faces.astype(np.int32).reshape(-1))
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(len(faces), dtype=np.int32) * 4)
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), dtype=bool))
    mesh.update(calc_edges=True)
    return mesh


class Nodes:
    """A node tree written as calls: each returns the node's first output."""

    def __init__(self, tree):
        self.tree = tree
        tree.nodes.clear()

    def add(self, kind, inputs=None, out=0, **settings):
        node = self.tree.nodes.new(kind)
        for key, value in settings.items():
            setattr(node, key, value)
        for key, value in (inputs or {}).items():
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, node.inputs[key])
            else:
                node.inputs[key].default_value = value
        return node.outputs[out] if len(node.outputs) else node

    def math(self, operation, a, b=0.0, clamp=False):
        return self.add("ShaderNodeMath", {0: a, 1: b}, operation=operation, use_clamp=clamp)

    def mix(self, amount, a, b):
        return self.add("ShaderNodeMix", {0: amount, 6: a, 7: b}, out=2, data_type="RGBA")

    def ramp(self, value, *stops):
        node = self.tree.nodes.new("ShaderNodeValToRGB")
        self.tree.links.new(value, node.inputs[0])
        elements = node.color_ramp.elements
        while len(elements) < len(stops):
            elements.new(0.5)
        for element, (at, color) in zip(elements, stops):
            element.position = at
            element.color = color if len(color) == 4 else (*color, 1)
        return node.outputs[0]

    def noise(self, vector, scale, detail=6.0, rough=0.5, distortion=0.0, **settings):
        return self.add("ShaderNodeTexNoise", {
            "Vector": vector, "Scale": scale, "Detail": detail,
            "Roughness": rough, "Distortion": distortion}, **settings)

    def scaled(self, vector, scale, location=(0, 0, 0)):
        return self.add("ShaderNodeMapping", {"Vector": vector, "Scale": scale, "Location": location})


def material(name):
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    return made, Nodes(made.node_tree)


def scatter(scene, name, points, turns, sizes, things):
    """`things` strewn over `points`, one picked at random for each."""
    kinds = bpy.data.collections.new(name + "-kinds")
    # Out of the scene itself, but not out of what else strews it.
    for thing in dict.fromkeys(things):
        if thing.name in scene.collection.objects:
            scene.collection.objects.unlink(thing)
        kinds.objects.link(thing)
    mesh = bpy.data.meshes.new(name)
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", np.asarray(points, np.float32).reshape(-1))
    for key, kind, values in (("turn", "FLOAT_VECTOR", turns), ("size", "FLOAT", sizes)):
        field = "vector" if kind == "FLOAT_VECTOR" else "value"
        mesh.attributes.new(key, kind, "POINT").data.foreach_set(field, np.asarray(values, np.float32).reshape(-1))
    host = put(scene, name, mesh)
    tree = bpy.data.node_groups.new(name, "GeometryNodeTree")
    tree.interface.new_socket("Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
    tree.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")
    n = Nodes(tree)
    geometry = n.add("NodeGroupInput")
    turn = n.add("GeometryNodeInputNamedAttribute", {"Name": "turn"}, data_type="FLOAT_VECTOR")
    size = n.add("GeometryNodeInputNamedAttribute", {"Name": "size"}, data_type="FLOAT")
    picked = n.add("GeometryNodeCollectionInfo", {
        "Collection": kinds, "Separate Children": True, "Reset Children": True})
    placed = n.add("GeometryNodeInstanceOnPoints", {
        "Points": geometry, "Instance": picked, "Pick Instance": True,
        "Rotation": turn, "Scale": size})
    n.add("NodeGroupOutput", {0: placed})
    host.modifiers.new(name, "NODES").node_group = tree
    return host


def sky_light(scene, elevation, azimuth, strength=1.0, **settings):
    """Daylight from an analytic sky, `azimuth` degrees to the right of +y."""
    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    n = Nodes(world.node_tree)
    sky = n.add("ShaderNodeTexSky", sky_type="MULTIPLE_SCATTERING",
                sun_elevation=math.radians(elevation), sun_rotation=math.radians(azimuth), **settings)
    n.add("ShaderNodeOutputWorld", {0: n.add("ShaderNodeBackground", {0: sky, 1: strength})})
    return n


def render(scene, path, kind="PNG", depth="8"):
    scene.render.filepath = path
    scene.render.image_settings.file_format = kind
    scene.render.image_settings.color_mode = "RGBA" if scene.render.film_transparent else "RGB"
    scene.render.image_settings.color_depth = depth
    bpy.ops.render.render(write_still=True)


def sight(width, height, at, pitch, hfov):
    """The way every pixel of a picture looks, from the top left on."""
    across = math.tan(math.radians(hfov / 2))
    x = ((np.arange(width) + 0.5) / width * 2 - 1) * across
    y = (1 - (np.arange(height) + 0.5) / height * 2) * across * height / width
    x, y = np.meshgrid(x, y)
    c, s = math.cos(math.radians(pitch)), math.sin(math.radians(pitch))
    way = np.stack([x, c - y * s, s + y * c], -1)
    return way / np.linalg.norm(way, axis=-1, keepdims=True)


def save_gray(path, values):
    """`values` (0 to 1, the first row on top) as a gray PNG, untouched by
    color management."""
    h, w = values.shape
    image = bpy.data.images.new("map", w, h, alpha=False, float_buffer=False, is_data=True)
    v = np.clip(values[::-1], 0, 1).astype(np.float32).reshape(-1)
    image.pixels.foreach_set(np.stack([v, v, v, np.ones_like(v)], -1).reshape(-1))
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()
