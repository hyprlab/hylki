// The sky over the woods, and the last rows of trees, no more than a shade.
void main() {
    vec3 dir = normalize(vDir);
    float toward = max(dot(dir, SUN), 0.0);
    vec3 c = haze(dir);
    // Thin high clouds.
    vec2 q = dir.xy / (dir.z + 0.22);
    float veil = block(vec3(q * vec2(0.10, 0.26) + vec2(0.0010, 0.0) * uSecs, 0.2)).b + 0.35 * block(vec3(q * vec2(0.5, 1.1), 0.6)).g;
    c = mix(c, c * 0.75 + vec3(0.14, 0.14, 0.17) + vec3(0.30, 0.14, 0.05) * pow(toward, 5.0) * uBright, 0.75 * smoothstep(0.42, 0.85, veil) * smoothstep(0.03, 0.30, dir.z));
    c += vec3(12.0, 9.0, 5.6) * uBright * smoothstep(0.99982, 0.99992, toward);
    for (int i = 0; i < 3; i++) {
        float n = float(i), many = 34.0 - 8.0 * n, x = atan(dir.x, dir.y) * many + 5.3 * n, top = 0.0;
        for (int k = -1; k <= 1; k++) {
            vec2 h = hash2(vec2(floor(x) + float(k), n + 3.0));
            float d = abs(fract(x) - float(k) - 0.15 - 0.7 * h.x), tall = (0.080 + 0.060 * h.y) * (0.75 + 0.18 * n);
            // Uneven, as boughs are.
            float edge = d * (0.21 - 0.03 * n) + 0.016 * (block(vec3(dir.x * 5.0, dir.z * 17.0, n * 0.3 + h.x)).g - 0.45);
            top = max(top, smoothstep(0.012, -0.006, dir.z - tall + edge));
        }
        c = mix(c, c * mix(vec3(0.88, 0.90, 0.94), vec3(0.76, 0.81, 0.88), 0.4 * n), top * (1.0 - 0.7 * pow(toward, 60.0) * uBright));
    }
    oColor = vec4(shown(c), 1.0);
}
