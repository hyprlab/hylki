// The light of a short winter day and the frosty air it goes through: the
// drawing and the ray tracing go by the same.
const vec3 SUN = vec3(0.4080, 0.8790, 0.2470);
// What is left of the sun's light so low, and what a level place gets from
// the whole sky.
const vec3 SUNBEAM = vec3(12.6, 7.6, 3.75);

// The sky, with a haze low down that the sun lights up.
vec3 dome(vec3 dir, float bright) {
    float up = max(dir.z, 0.0), toward = max(dot(dir, SUN), 0.0);
    float side_ = 0.5 + 0.5 * dot(normalize(dir.xy + 1e-5), normalize(SUN.xy));
    vec3 c = mix(vec3(0.46, 0.60, 0.88), vec3(0.105, 0.235, 0.590), 1.0 - exp(-up * 2.7));
    // Rosy low down opposite the sun, gold beneath it.
    vec3 low = mix(vec3(0.50, 0.49, 0.68), vec3(1.12, 0.70, 0.42), side_ * side_ * side_);
    c = mix(c, low, exp(-up * 6.0) * (0.55 + 0.35 * side_));
    c += vec3(1.0, 0.66, 0.36) * bright * (0.14 * pow(toward, 5.0) + 0.45 * pow(toward, 28.0) + 2.0 * pow(toward, 240.0));
    return c;
}

// What a thing far off fades into.
vec3 haze(vec3 dir, float bright) {
    return dome(normalize(vec3(dir.xy, max(dir.z, 0.0) * 0.6 + 0.055)), bright) * 0.90;
}

// How much of what is there is gone in the frost that hangs in the air. It
// lies low, and there is less higher up.
float misty(float far, float z) {
    float thick = far / 74.0 * (0.45 + 0.55 * exp(-max(z, 0.0) / 9.0));
    return 1.0 - exp(-pow(thick, 1.30));
}

vec3 through_air(vec3 light, vec3 dir, float far, float z, float bright) {
    return mix(light, haze(dir, bright), misty(far, z));
}

// What a ray sees that gets out of the wood: trees that go on in the haze,
// the sky over them, and snow below.
vec3 beyond(vec3 dir, float bright) {
    if (dir.z < 0.0) return mix(haze(dir, bright) * 0.62, vec3(0.30, 0.37, 0.52), min(-dir.z * 3.0, 1.0));
    vec3 trees = haze(dir, bright) * mix(vec3(0.50, 0.54, 0.62), vec3(0.95), pow(max(dot(dir, SUN), 0.0), 40.0));
    return mix(trees, dome(dir, bright), smoothstep(0.10, 0.34, dir.z));
}

float hashed(vec2 p) {
    uvec2 q = uvec2(ivec2(p) + 32768) * uvec2(1597334673u, 3812015801u);
    uint n = (q.x ^ q.y) * 1597334673u;
    return float(n ^ (n >> 15u)) / 4294967295.0;
}

// Soft noise, and how it leans.
vec3 swell(vec2 p) {
    vec2 at = floor(p), f = p - at;
    vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0), du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    float a = hashed(at), b = hashed(at + vec2(1.0, 0.0)), c = hashed(at + vec2(0.0, 1.0)), d = hashed(at + vec2(1.0, 1.0));
    return vec3(a + (b - a) * u.x + (c - a) * u.y + (a - b - c + d) * u.x * u.y - 0.5, du * (vec2(b - a, c - a) + (a - b - c + d) * u.yx));
}

// Where the creek runs, as in land.rs.
float course(float y) {
    return -1.30 - 0.55 * sin(y * 0.42 + 0.5) - 0.011 * y * y;
}

// How its skin leans at a place seen from `far` away: slow black water that
// comes toward the eye, smooth but for long wrinkles.
vec2 rippled(vec2 p, float secs, float far) {
    vec2 q = vec2(p.x - course(p.y), p.y + 0.21 * secs), lean = vec2(0.0), size = vec2(2.6, 0.9);
    float much = 0.030;
    for (int i = 0; i < 4; i++) {
        float n = float(i), seen = smoothstep(0.55, 0.12, far * 0.0022 * size.x);
        vec3 s = swell(q * size + vec2(0.07 + 0.04 * n, 0.15 + 0.12 * n) * secs + 17.0 * n);
        vec3 t = swell(q.yx * size.yx * 1.13 - vec2(0.07, 0.06 + 0.04 * n) * secs + 5.0 * n);
        lean += much * seen * size * (s.yz + t.zy);
        size *= 2.2;
        much *= 0.34;
    }
    return lean;
}
