// The walls of foam's bubbles, 1 on them and 0 within.
float web(vec2 p) {
    vec2 at = floor(p), f = fract(p);
    float one = 9.0, two = 9.0;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 g = vec2(i, j);
        float a = hash(at + g), b = hash(at + g + 31.7);
        float d = length(g + 0.5 + 0.40 * vec2(sin(a * TAU + 0.5 * uSecs), cos(b * TAU + 0.4 * uSecs)) - f);
        if (d < one) { two = one; one = d; } else two = min(two, d);
    }
    return 1.0 - smoothstep(0.0, 0.42, two - one);
}

// Foam that covers so much of the water: whole where it is thick, and lace
// where little is left of it. Also how thick it is there.
vec2 foam_at(vec2 p, float cover, float near) {
    if (cover <= 0.01) return vec2(0.0);
    vec2 q = p + 0.22 * vec2(texture(uBlock, vec3(p / 2.3, 0.02 * uSecs)).a, texture(uBlock, vec3(p / 2.3, 0.5)).a);
    float net = 0.50 * web(q * 2.6) + 0.30 * web(q * 6.1 + 7.0) + 0.38 * texture(uBlock, vec3(q / 1.7, 0.03 * uSecs)).g;
    // Up close it is made of bubbles.
    if (near > 0.0) net += near * 0.30 * (web(p * 17.0) - 0.45);
    float body = clamp((net + cover - 0.98) * 1.15, 0.0, 1.0);
    return vec2(smoothstep(0.0, 0.30, body) * min(cover * 1.8, 1.0), body);
}

// The light on it: white, a little warm, and in its own shade lower down.
vec3 foam_light(float body, float open) {
    return mix(vec3(0.62, 0.53, 0.60), vec3(1.34, 1.16, 1.05), 0.25 + 0.75 * body) * (0.72 + 0.28 * open);
}

// How much a thing is out where the small island is. There one sees the shaded
// side of whole crowns: what gets through one leaf, those behind it have kept.
float crowns(float far) {
    return smoothstep(170.0, 235.0, far);
}

vec3 airy(vec3 light, vec3 off, float clear) {
    float far = length(off);
    vec3 dir = off / far;
    vec3 haze = mix(vec3(0.60, 0.30, 0.42), sky(normalize(vec3(dir.xy, 0.05))), 0.12 + 0.88 * pow(max(dot(dir, uSun), 0.0), 9.0)) * 0.80;
    return mix(haze, light, exp(-far / clear));
}
