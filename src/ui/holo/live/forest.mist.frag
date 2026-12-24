uniform float uDown;     // -1 as the water has it

void main() {
    vec3 dir = normalize(vDir);
    dir.z *= uDown;
    vec3 c = mist(dir);
    // Trunks far back, no more than a shade.
    for (int i = 0; i < 3; i++) {
        float n = float(i), many = 9.0 + 7.0 * n;
        float x = dir.x / max(dir.y, 0.1) * many + 3.7 * n + 0.05 * dir.z, cell = floor(x);
        vec2 h = hash2(vec2(cell, n));
        float d = abs(fract(x) - 0.3 - 0.4 * h.x), wide = 0.05 + 0.10 * h.y;
        c = mix(c, c * vec3(0.62, 0.70, 0.68), smoothstep(wide + 0.05, wide, d) * step(0.35, h.y) * (0.30 + 0.22 * n));
    }
    oColor = vec4(shown(c), 1.0);
}
