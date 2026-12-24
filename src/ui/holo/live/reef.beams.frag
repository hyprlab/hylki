// Beams that the waves let through, what drifts in the water, and strings of
// bubbles.
void main() {
    vec3 dir = normalize(vDir);
    vec2 q = vec2(dir.x, dir.z) / dir.y;
    vec2 from = vec2(0.58, 2.35), way = q - from;
    float a = atan(way.x, -way.y), down = length(way);
    float beam = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        float s = block(vec3(a * (1.7 + 1.9 * n) + (0.006 - 0.004 * n) * uSecs, 0.21 + 0.3 * n, 0.016 * uSecs * (1.0 + 0.4 * n))).b;
        beam += smoothstep(0.50, 0.86, s) * (0.62 - 0.14 * n);
    }
    beam *= smoothstep(3.15, 1.55, down) * (0.75 + 0.25 * sin(uSecs * 0.5 + a * 9.0));
    vec3 light = vec3(0.055, 0.40, 0.44) * beam * 0.60;
    float cover = 0.0;
    // Specks, some sharp and some not.
    for (int i = 0; i < 4; i++) {
        float n = float(i), off = 0.9 + 1.1 * n, size = 0.34 + 0.12 * n;
        vec2 p = (q * off + vec2(0.030 * uSecs + 0.10 * sin(0.2 * uSecs + n), 0.05 * sin(0.17 * uSecs + 2.0 * n) - 0.012 * uSecs)) / size + 5.3 * n;
        vec2 cell = floor(p), h = hash2(cell);
        float d = length(fract(p) - 0.2 - 0.6 * h) * size;
        light += vec3(0.42, 0.66, 0.62) * smoothstep(0.0045 + 0.004 / off, 0.0, d) * step(0.45, hash(cell + 3.0)) * 0.42;
    }
    // Bubbles, in strings from a few places on the bottom.
    for (int i = 0; i < 4; i++) {
        float n = float(i), off = 3.4 + 1.3 * n;
        float x0 = i == 0 ? -0.66 : i == 1 ? 0.74 : i == 2 ? -0.50 : 0.60;
        vec2 p = q * off - vec2(x0 * off, 0.0);
        float bout = smoothstep(0.25, 0.75, sin(uSecs * (0.11 + 0.02 * n) + 1.9 * n));
        float up = p.y * 2.1 - uSecs * 0.95, cell = floor(up);
        float h = hash(vec2(cell, n)), h2 = hash(vec2(cell, n + 8.0));
        vec2 mid = vec2(0.10 * sin(p.y * 3.1 + 1.7 * uSecs * 0.4 + 6.0 * h) + 0.16 * (h2 - 0.5), 0.0);
        float r = 0.016 + 0.028 * h * h;
        vec2 d = (vec2(p.x, (fract(up) - 0.5) / 2.1) - mid) / r;
        float l = length(d);
        float in_ = smoothstep(1.0, 0.86, l) * step(0.30, h2) * bout;
        float rim = smoothstep(0.55, 1.0, l), shine = smoothstep(0.38, 0.12, length(d - vec2(0.30, 0.42)));
        light += (vec3(0.42, 0.82, 0.88) * rim * 0.75 + vec3(1.0) * shine * 0.9 + 0.05) * in_;
        cover = max(cover, in_ * (0.20 + 0.45 * rim));
    }
    oColor = vec4(light, cover);
}
