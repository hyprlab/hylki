uniform float uDown;     // -1 as the water has it

void main() {
    vec3 dir = normalize(vDir);
    dir.z *= uDown;
    vec3 c = mist(dir);
    // Trunks far back, no more than a shade. Their feet are lost in what
    // grows there and in the mist, which lies thickest over the ground.
    float ahead = max(dir.y, 0.1), up = dir.z / ahead;
    for (int i = 0; i < 3; i++) {
        float n = float(i), many = 9.0 + 7.0 * n, side_ = dir.x / ahead;
        float x = side_ * many + 3.7 * n + 0.05 * dir.z, cell = floor(x);
        vec2 h = hash2(vec2(cell, n));
        // None is quite straight, or as wide all the way.
        x += 0.05 * (block(vec3(0.31 * cell, 0.9 * up, 0.2 * n)).g - 0.5) + 0.12 * (h.x - 0.5) * up;
        float d = abs(x - cell - 0.3 - 0.4 * h.x), foot = exp(-max(up + 0.02, 0.0) * 13.0);
        float wide = (0.05 + 0.10 * h.y) * (1.0 + 0.55 * foot + 0.35 * (block(vec3(side_ * 2.0, 1.7 * up, 0.7 + n)).r - 0.5));
        float trunk = smoothstep(wide + 0.04 + 0.05 * foot, wide - 0.02, d) * step(0.35, h.y);
        trunk *= smoothstep(-0.03, 0.26 + 0.06 * h.x, up);
        c = mix(c, c * vec3(0.62, 0.70, 0.68), trunk * (0.30 + 0.22 * n));
        // Shrubs, one row behind the other.
        float high = 0.015 + 0.035 * n + 0.16 * (block(vec3(side_ * (1.1 + 0.5 * n), 0.4, 0.3 * n)).r - 0.42) + 0.035 * (block(vec3(side_ * 7.0, 2.0 * up, 0.5 * n)).g - 0.5);
        c = mix(c, c * vec3(0.70, 0.80, 0.74), smoothstep(0.030, -0.030, up - high) * smoothstep(-0.10, 0.05, up) * 0.30);
    }
    oColor = vec4(shown(c), 1.0);
}
