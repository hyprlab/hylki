// What the forest's air and its brook do with light: the drawing and the ray
// tracing go by the same.
const vec3 SUN = vec3(-0.2604, 0.5809, 0.7712);
// How wide the roof is before it goes on again, and how high up.
const float ROOFED = 17.0, HIGH = 13.0;

// What comes down from the sun where nothing is in its way. It pales behind
// the clouds the rain comes from.
vec3 sunlight(float bright) {
    return vec3(15.5, 12.6, 8.4) * bright;
}

// Where a place lies under the roof, as the sun has it. High up it stirs a
// little.
vec2 roofed(vec3 at, float secs) {
    return (at.xy + SUN.xy / SUN.z * (HIGH - at.z) + 0.10 * vec2(sin(0.31 * secs), cos(0.23 * secs))) / ROOFED;
}

// The mist one looks into: light where the forest is open ahead and above,
// and gold toward the sun.
vec3 mist(vec3 dir, float bright) {
    float up = clamp(dir.z * 1.15 + 0.16, 0.0, 1.0);
    vec3 c = mix(vec3(0.155, 0.205, 0.165), vec3(0.95, 1.12, 0.98), up * up * (1.6 - 0.6 * up));
    float ahead = exp(-pow((dir.x - 0.02) * 1.9, 2.0)) * step(0.0, dir.y);
    float toward = max(dot(dir, SUN), 0.0);
    c *= 0.55 + 0.70 * ahead;
    return c + vec3(0.95, 0.80, 0.42) * bright * (0.10 * pow(toward, 2.0) + 0.42 * pow(toward, 7.0));
}

// What a ray sees that gets out: the mist, and overhead leaves with the sky
// between them.
vec3 beyond(vec3 dir, float bright) {
    vec3 above = vec3(1.55, 1.85, 1.75) * (0.75 + 0.35 * bright);
    return mix(mist(dir, bright), above, 0.80 * smoothstep(0.35, 0.95, dir.z));
}

// How much of what is there is gone behind the mist after a way through it.
// It lies over the brook, and there is less higher up.
float misty(float far, float z) {
    float thick = far / (21.0 + 1.6 * max(z, 0.0));
    return 1.0 - exp(-pow(thick, 1.55));
}

vec3 through_air(vec3 light, vec3 dir, float far, float z, float bright) {
    return mix(light, mist(dir, bright), misty(far, z));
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

float course(float y) {
    return 0.55 * sin(y * 0.36 + 0.4) + 0.05 * y;
}

// How the brook's skin leans at a place seen from `far` away: it runs toward
// the eye, in wrinkles that are longer along it, and rings spread where it
// rains.
vec2 rippled(vec2 p, float secs, float rain, float far) {
    vec2 q = vec2(p.x - course(p.y), p.y + 0.16 * secs);
    vec2 lean = vec2(0.0);
    float much = 0.040;
    vec2 size = vec2(1.9, 1.1);
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        // What is finer than the picture has points for only blurs.
        float seen = smoothstep(0.55, 0.12, far * 0.0022 * size.x);
        vec3 s = swell(q * size + vec2(0.13 + 0.05 * n, 0.21 + 0.17 * n) * secs + 17.0 * n);
        vec3 t = swell(q.yx * size.yx * 1.13 - vec2(0.09, 0.11 + 0.04 * n) * secs + 5.0 * n);
        lean += much * seen * size * (s.yz + t.zy);
        size *= 2.3;
        much *= 0.36;
    }
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        vec2 g = p * (2.1 + 0.8 * n) + 7.0 * n, cell = floor(g);
        float beat = secs * (0.70 + 0.2 * n) + 9.0 * hashed(cell + n), age = fract(beat), turn = floor(beat);
        if (hashed(cell + 31.0 * turn) > 0.10 + 1.1 * rain) continue;
        vec2 d = g - cell - 0.32 - 0.36 * vec2(hashed(cell + 3.7 * turn), hashed(cell - 5.3 * turn));
        float r = length(d), ring = r - 0.34 * age;
        lean += d / max(r, 0.01) * sin(ring * 52.0) * exp(-ring * ring * 420.0) * (1.0 - age) * (1.0 - age) * smoothstep(0.34, 0.24, r) * 0.15 * smoothstep(12.0, 4.0, far);
    }
    return lean;
}
