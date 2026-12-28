// The air over the pasture on a clear day in June: the drawing and the ray
// tracing go by the same.
const vec3 SUN = vec3(0.6166, 0.5955, 0.5150);
// The sun's light on what faces it, and what falls from the whole sky on
// something level.
const vec3 SUNBEAM = vec3(13.4, 12.0, 9.7);
const vec3 SKYFALL = vec3(0.34, 0.52, 0.86);

// The sky without its clouds.
vec3 dome(vec3 dir) {
    float up = max(dir.z, 0.0), toward = max(dot(dir, SUN), 0.0);
    vec3 c = mix(vec3(0.190, 0.450, 0.930), vec3(0.020, 0.135, 0.590), 1.0 - exp(-up * 4.6));
    c = mix(c, vec3(0.520, 0.720, 0.980), exp(-up * 15.0) * 0.85);
    c += vec3(1.0, 0.94, 0.82) * (0.070 * pow(toward, 5.0) + 0.16 * pow(toward, 26.0) + 0.9 * pow(toward, 420.0));
    return c;
}

// What comes from there with the clouds that hang about in it.
vec3 lofty(vec3 dir) {
    return mix(dome(dir), vec3(0.80, 0.82, 0.84), 0.36);
}

// What a thing so far off fades into.
vec3 haze(vec3 dir) {
    return mix(dome(normalize(vec3(dir.xy, 0.05))) * vec3(0.80, 0.90, 1.0), vec3(0.62, 0.70, 0.80), 0.45);
}

// Blue goes first, and there is less of it all higher up.
vec3 through_air(vec3 light, vec3 dir, float far, float z) {
    float thick = far / 7600.0 * (0.30 + 0.70 * exp(-max(z, 0.0) / 420.0));
    return mix(light, haze(dir), 1.0 - exp(-thick * vec3(0.72, 1.0, 1.52)));
}

float hashed(vec2 p) {
    uvec2 q = uvec2(ivec2(p) + 32768) * uvec2(1597334673u, 3812015801u);
    uint n = (q.x ^ q.y) * 1597334673u;
    return float(n ^ (n >> 15u)) / 4294967295.0;
}

float mild(vec2 p) {
    vec2 at = floor(p), f = p - at, u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hashed(at), hashed(at + vec2(1.0, 0.0)), u.x), mix(hashed(at + vec2(0.0, 1.0)), hashed(at + 1.0), u.x), u.y);
}

// The shadows of the clouds that drift over the land: 1 in the sun.
float cloudless(vec2 p, float secs) {
    vec2 q = p - vec2(4.6, 1.5) * secs;
    q += 30.0 * vec2(mild(q / 83.0 + 7.0), mild(q / 71.0 + 31.0));
    float lie = 0.66 * mild(q / 236.0 + 0.37) + 0.34 * mild(q / 97.0 + 3.1);
    // Close to the eye there is always some sun.
    return 1.0 - 0.74 * smoothstep(0.54, 0.74, lie) * (0.55 + 0.45 * smoothstep(6.0, 60.0, length(p)));
}
