#!/usr/bin/env python3
"""Compile the ray tracing shaders of Holo Mode's Ultra quality.

Vulkan takes its shaders compiled, and nothing in the build does that: run
this after a change to one of the SCENES' sources in src/ui/holo/live and
commit the rays.spv it writes. It needs libshaderc (Fedora: libshaderc)."""

import ctypes
import pathlib
import sys
import zlib

HERE = pathlib.Path(__file__).resolve().parent.parent / "src/ui/holo/live"
# What each scene's is made of, in order, and where the outcome goes.
SCENES = {
    "ultra": ["ultra/tracing.glsl", "ultra/water.glsl", "ultra/rays.comp"],
    "island": ["ultra/tracing.glsl", "island/air.glsl", "forest.kinds.glsl", "island/kinds.glsl", "island/colors.glsl", "island/rays.comp"],
    "firs": ["ultra/tracing.glsl", "firs/kinds.glsl", "firs/air.glsl", "firs/rays.comp"],
    "pasture": ["ultra/tracing.glsl", "pasture/air.glsl", "pasture/kinds.glsl", "pasture/rays.comp"],
    "jungle": ["ultra/tracing.glsl", "jungle/air.glsl", "jungle/colors.glsl", "jungle/rays.comp"],
}
HEAD = "#version 460\n#extension GL_EXT_ray_query : require\n"

COMPUTE = 2
VULKAN_1_2 = (1 << 22) | (2 << 12)
SPIRV_1_5 = 0x010500
FASTER = 2

lib = ctypes.CDLL("libshaderc_shared.so.1")
for name in ("compiler_initialize", "compile_options_initialize", "compile_into_spv"):
    getattr(lib, f"shaderc_{name}").restype = ctypes.c_void_p
lib.shaderc_result_get_error_message.restype = ctypes.c_char_p
lib.shaderc_result_get_length.restype = ctypes.c_size_t
lib.shaderc_result_get_bytes.restype = ctypes.c_void_p


def make(scene, parts):
    source = (HEAD + "".join((HERE / part).read_text() for part in parts)).encode()
    options = ctypes.c_void_p(lib.shaderc_compile_options_initialize())
    lib.shaderc_compile_options_set_target_env(options, 0, ctypes.c_uint32(VULKAN_1_2))
    lib.shaderc_compile_options_set_target_spirv(options, SPIRV_1_5)
    lib.shaderc_compile_options_set_optimization_level(options, FASTER)
    result = ctypes.c_void_p(
        lib.shaderc_compile_into_spv(
            ctypes.c_void_p(lib.shaderc_compiler_initialize()), source, ctypes.c_size_t(len(source)), COMPUTE, b"rays.comp", b"main", options
        )
    )
    said = lib.shaderc_result_get_error_message(result).decode()
    if lib.shaderc_result_get_compilation_status(result) != 0:
        sys.exit(said)
    made = ctypes.string_at(lib.shaderc_result_get_bytes(result), lib.shaderc_result_get_length(result))
    (HERE / scene / "rays.spv").write_bytes(made)
    # What it was made of, for the test that tells whether it still is.
    (HERE / scene / "rays.sum").write_text(f"{zlib.crc32(source):08x}\n")
    print(f"{scene}/rays.spv: {len(made)} bytes", said)


for scene, parts in SCENES.items():
    make(scene, parts)
