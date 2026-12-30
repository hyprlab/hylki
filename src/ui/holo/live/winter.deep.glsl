uniform highp sampler2D uFar;

// How far off the next thing is. That picture is a small one, in which a
// thin twig is too wide: the furthest of the points around is the right one.
float far_at() {
    vec2 one = 1.0 / vec2(textureSize(uFar, 0));
    float most = 0.0;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 h = textureLod(uFar, gl_FragCoord.xy / uSize + vec2(i, j) * one, 0.0).rg;
        float z = (h.r * 65280.0 + h.g * 255.0) / 65535.0 * 150.0;
        most = max(most, z < 0.01 ? 1e4 : z);
    }
    return most;
}

float lit(vec3 p) {
    vec3 s = from_sun(p);
    if (any(greaterThan(abs(s.xy - 0.5), vec2(0.495)))) return 0.5;
    return 1.0 - smoothstep(0.0, 0.3, (kept(s.xy) - s.z) * 100.0);
}
