// What the planet and its rings look like from above, painted once: the
// clouds of the planet all the way round it, and the rings from the inner
// edge to the outer.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform float uRings;

const vec3 AXIS = vec3(0.0, 0.0, 1.0);

// Round a point of the ball, as a storm turns what is near it.
vec3 storm(vec3 p, float lon, float lat, float wide, float turn) {
    vec3 eye = vec3(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
    vec3 off = p - eye;
    off.z *= 1.7;
    float near = exp(-dot(off, off) / (wide * wide));
    float a = turn * near;
    return normalize(p * cos(a) + cross(eye, p) * sin(a) + eye * dot(eye, p) * (1.0 - cos(a)));
}

vec3 color_of(float t) {
    const vec3 DEEP = vec3(0.045, 0.090, 0.150), SEA = vec3(0.110, 0.250, 0.300), CREAM = vec3(0.740, 0.520, 0.330);
    const vec3 CORAL = vec3(0.560, 0.200, 0.110), PLUM = vec3(0.170, 0.065, 0.085), PALE = vec3(0.900, 0.780, 0.620);
    t = clamp(t, 0.0, 1.0) * 5.0;
    vec3 c = mix(DEEP, SEA, smoothstep(0.0, 1.0, t));
    c = mix(c, PLUM, smoothstep(1.0, 1.7, t));
    c = mix(c, CORAL, smoothstep(1.7, 2.6, t));
    c = mix(c, CREAM, smoothstep(2.6, 3.8, t));
    return mix(c, PALE, smoothstep(3.8, 5.0, t));
}

vec4 clouds() {
    float lon = vUv.x * TAU, lat = (vUv.y - 0.5) * 0.5 * TAU;
    vec3 home = vec3(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat)), p = home;
    p = storm(p, 5.10, -0.37, 0.150, 4.6);
    p = storm(p, 5.62, -0.42, 0.070, -4.0);
    p = storm(p, 3.10, 0.52, 0.090, 3.4);
    p = storm(p, 1.70, -0.62, 0.080, 4.0);
    p = storm(p, 0.60, 0.30, 0.060, -3.6);
    // Every current carries the finer ones along: what is soft at first ends
    // in curls and threads.
    float size = 0.34, push = 0.105;
    float polar = smoothstep(0.55, 0.95, abs(home.z));
    for (int i = 0; i < 12; i++) {
        vec3 q = vec3(p.xy, p.z * mix(2.4, 1.0, polar)) * size + float(i) * 0.317;
        vec4 a = block(q), b = block(q.yzx + 0.5);
        vec3 swirl = vec3(a.b, a.a, b.b) - 0.5;
        // Along the bands it is quick, across them slow; at the poles the
        // storms go round as they like.
        vec3 move = cross(p, swirl);
        move.z *= 0.34;
        p = normalize(p + move * push * mix(1.0, 2.2, polar));
        size *= 1.36;
        push *= 0.86;
    }
    float z = p.z;
    float bands = 0.47 + 0.20 * sin(z * 13.0 + 0.9) + 0.12 * sin(z * 29.0 + 2.0) + 0.06 * sin(z * 61.0 + 1.0);
    bands += 0.30 * (block(vec3(0.21, 0.4, z * 1.35)).b - 0.5) + 0.10 * (block(vec3(0.7, 0.1, z * 5.2)).a - 0.5);
    // Threads drawn out along the currents.
    float grain = block(vec3(p.xy * 0.9, p.z * 6.0)).b, thread = 1.0 - abs(2.0 * block(vec3(p.xy * 1.3 + 0.4, p.z * 10.0)).a - 1.0);
    bands += 0.20 * (grain - 0.5) + 0.10 * (thread * thread - 0.4);
    // At the poles there are no bands, only storm beside storm.
    float whirl = block(p * 1.15 + 0.6).b * 0.6 + block(p * 2.4).a * 0.4;
    bands = mix(bands, 0.10 + 0.9 * whirl, 0.8 * polar);
    float cold = smoothstep(0.50, 0.90, abs(home.z) + 0.10 * (grain - 0.5));
    vec3 c = color_of(0.16 + 0.80 * bands);
    c = mix(c, mix(vec3(0.030, 0.075, 0.130), vec3(0.230, 0.420, 0.470), smoothstep(0.2, 0.9, bands)), cold);
    // The eye of the great storm.
    vec3 eye = vec3(cos(-0.37) * cos(5.10), cos(-0.37) * sin(5.10), sin(-0.37));
    vec3 off = home - eye;
    off.z *= 1.75;
    float red = smoothstep(0.165, 0.085, length(off) + 0.05 * (bands - 0.5));
    c = mix(c, vec3(0.62, 0.150, 0.070) * (0.60 + 0.8 * bands), 0.80 * red);
    c *= 0.80 + 0.40 * thread;
    return vec4(sqrt(c), bands);
}

vec4 rings() {
    float r = mix(INNER, OUTER, vUv.x);
    // Ringlets within ringlets.
    float a = block(vec3(r * 0.9, 0.3, 0.1)).b, b = block(vec3(r * 3.7, 0.6, 0.2)).a, c = block(vec3(r * 13.0, 0.1, 0.8)).b;
    float d = hash(vec2(floor(vUv.x * 900.0), 3.0));
    float thick = 0.30 + 0.55 * a + 0.40 * (b - 0.5) + 0.35 * (c - 0.5) + 0.16 * (d - 0.5);
    // The inner one is a veil, the middle one dense, then a gap and the
    // outer one, with a hairline in it.
    thick *= mix(0.22, 1.0, smoothstep(1.46, 1.56, r));
    thick *= 1.0 - 0.96 * smoothstep(1.985, 1.995, r) * smoothstep(2.075, 2.065, r);
    thick *= 1.0 - 0.90 * smoothstep(2.280, 2.284, r) * smoothstep(2.300, 2.296, r);
    thick *= mix(1.0, 0.62, smoothstep(2.05, 2.08, r));
    thick *= smoothstep(INNER, INNER + 0.05, r) * smoothstep(OUTER, OUTER - 0.012, r);
    vec3 tone = mix(vec3(0.50, 0.34, 0.27), vec3(0.93, 0.84, 0.74), clamp(0.15 + 0.6 * a + 0.5 * (b - 0.3), 0.0, 1.0));
    tone = mix(tone, vec3(0.60, 0.66, 0.78), smoothstep(2.05, 2.30, r) * 0.6);
    return vec4(tone, clamp(thick, 0.0, 0.97));
}

void main() {
    oColor = uRings > 0.5 ? rings() : clouds();
}
