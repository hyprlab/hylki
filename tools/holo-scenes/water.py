"""A tile of water without seams: which way its surface leans (red, green) and
the web of light it throws on the bottom (blue)."""

import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import bpy
import numpy as np
from common import arguments

N = 512
rng = np.random.default_rng(5)
k = np.fft.fftfreq(N, 1 / N)
kx, ky = np.meshgrid(k, k)
size = np.hypot(kx, ky)
size[0, 0] = 1
# More of it across the wind than along.
along = (kx * 0.45 + ky * 0.89) / size
power = size ** -1.75 * np.exp(-(size / 60) ** 2) * (size > 1.5) * (0.35 + along ** 2)
wave = np.fft.fft2(rng.normal(size=(N, N))) * power
lean_x = np.fft.ifft2(1j * kx * wave).real
lean_y = np.fft.ifft2(1j * ky * wave).real
scale = 0.5 / (3.2 * np.sqrt((lean_x ** 2 + lean_y ** 2).mean() / 2))

# Light falls straight down, is bent where the surface leans, and lands here.
soft = np.exp(-(size / 15) ** 2)
bend_x = np.fft.ifft2(1j * kx * wave * soft).real
bend_y = np.fft.ifft2(1j * ky * wave * soft).real
reach = 11.0 / np.sqrt((bend_x ** 2 + bend_y ** 2).mean())
light = np.zeros((N, N))
y, x = np.mgrid[0:N, 0:N].astype(float)


def between(field, u, v):
    i, j = np.floor(u).astype(int), np.floor(v).astype(int)
    a, b = u - i, v - j
    at = lambda p, q: field[q % N, p % N]
    return (at(i, j) * (1 - a) + at(i + 1, j) * a) * (1 - b) + (at(i, j + 1) * (1 - a) + at(i + 1, j + 1) * a) * b


for _ in range(48):
    u, v = x + rng.random((N, N)), y + rng.random((N, N))
    p = u + reach * between(bend_x, u, v)
    q = v + reach * between(bend_y, u, v)
    np.add.at(light, (np.floor(q).astype(int) % N, np.floor(p).astype(int) % N), 1.0)
light = np.fft.ifft2(np.fft.fft2(light) * np.exp(-(size / 110) ** 2)).real / 48
light = np.clip(light / 5.0, 0, 1) ** 0.8

tile = np.stack([0.5 + lean_x * scale, 0.5 + lean_y * scale, light, np.ones((N, N))], -1)
image = bpy.data.images.new("water", N, N, alpha=False, is_data=True)
image.pixels.foreach_set(np.clip(tile, 0, 1).astype(np.float32).reshape(-1))
image.filepath_raw = arguments().get("OUT", "/tmp/water.png")
image.file_format = "PNG"
image.save()
