// What the ground and all that grows on it have in common, so that the one
// passes into the other.
uniform highp sampler2D uHeights;
uniform highp sampler2D uLit;
uniform vec3 uField;     // where the tables begin, and how far they go

float ground(vec2 p) {
    return textureLod(uHeights, (p - uField.xy) / uField.z, 0.0).r;
}

// How much of the sun a place gets past the hills.
float sunny(vec2 p) {
    vec2 at = (p - uField.xy) / uField.z;
    vec2 edge = abs(at - 0.5);
    return mix(textureLod(uLit, at, 0.0).r, 1.0, smoothstep(0.47, 0.498, max(edge.x, edge.y)));
}

// The shadows of the clouds that drift over: 1 in the sun.
float cloudless(vec2 p) {
    vec2 over = p * 1.0 - WIND * uSecs * 0.55;
    float lie = textureLod(uBlock, vec3(over / 640.0, 0.37), 0.0).b;
    return 1.0 - 0.62 * smoothstep(0.50, 0.74, lie);
}

// The butterflies near by: where they are, and how large a shadow each of
// them throws just now, 0 for none.
uniform vec4 uFlies[8];

// How much of the sun they leave to a place.
float past_flies(vec3 p) {
    float sun = 1.0;
    for (int i = 0; i < 8; i++) {
        vec3 to = uFlies[i].xyz - p;
        float up = dot(to, uSun), r = uFlies[i].w;
        if (r > 0.0 && up > 0.0) sun *= 1.0 - 0.72 * smoothstep(1.25 * r + 0.01 * up, 0.35 * r, length(to - up * uSun));
    }
    return sun;
}

// Gusts that run over the grass, 0 to 1.
float gust(vec2 p) {
    vec2 on = p - vec2(5.2, 1.9) * uSecs;
    float broad = textureLod(uBlock, vec3(on / 88.0, 0.11), 0.0).b;
    float fine = textureLod(uBlock, vec3((on - vec2(1.1, 0.7) * uSecs) / 31.0, 0.63), 0.0).a;
    return smoothstep(0.34, 0.86, 0.65 * broad + 0.35 * fine);
}

// How rank the grass is there: low and dense, or high and going to seed.
float rank(vec2 p) {
    return smoothstep(0.44, 0.66, 0.65 * textureLod(uBlock, vec3(p / 47.0, 0.93), 0.0).a + 0.35 * textureLod(uBlock, vec3(p / 13.0, 0.33), 0.0).b);
}

// What the grass takes of the light: drifts of fresh and dark green, olive
// where it is rank, and spots of another kind in between.
vec3 green(vec2 p) {
    float drift = 0.6 * textureLod(uBlock, vec3(p / 230.0, 0.21), 0.0).b + 0.4 * textureLod(uBlock, vec3(p / 57.0, 0.77), 0.0).a;
    vec4 spots = textureLod(uBlock, vec3(p / 17.0, 0.55), 0.0);
    float t = smoothstep(0.30, 0.72, drift);
    vec3 c = mix(vec3(0.040, 0.100, 0.013), vec3(0.098, 0.178, 0.020), t);
    c = mix(c, vec3(0.148, 0.225, 0.030), 0.75 * smoothstep(0.50, 0.70, spots.b));
    c = mix(c, vec3(0.028, 0.080, 0.016), 0.60 * smoothstep(0.52, 0.68, spots.a));
    return mix(c, vec3(0.138, 0.190, 0.030), 0.36 * rank(p));
}

// Where flowers stand in drifts: white, yellow, red and violet ones.
vec4 drifts(vec2 p) {
    vec4 a = textureLod(uBlock, vec3(p / 63.0, 0.15), 0.0), b = textureLod(uBlock, vec3(p / 49.0, 0.71), 0.0);
    vec4 fine = textureLod(uBlock, vec3(p / 9.0, 0.44), 0.0);
    vec4 d = vec4(a.b, a.a, b.b, b.a) + 0.16 * (fine.baba - 0.5);
    d = smoothstep(vec4(0.43, 0.42, 0.53, 0.48), vec4(0.63, 0.63, 0.70, 0.67), d);
    // Close by they stand where pasture/plan.rs has them.
    #define BELL(x, y, r) exp(-dot(p - vec2(x, y), p - vec2(x, y)) / (r * r))
    d.x += 0.9 * BELL(3.0, 5.6, 2.2) + 0.8 * BELL(-7.5, 13.0, 4.5);
    d.y += 0.8 * BELL(-3.4, 7.0, 2.6) + 0.8 * BELL(9.5, 14.0, 5.0);
    d.z += 1.0 * BELL(-2.3, 4.0, 1.5) + 0.9 * BELL(5.0, 9.5, 2.6) + 0.8 * BELL(-9.0, 20.0, 5.0);
    d.w += 0.9 * BELL(2.5, 3.7, 1.1) + 0.9 * BELL(-5.2, 9.0, 2.3);
    return min(d, 1.0);
}

// What they do to the color of a slope too far off to see any one of them.
vec3 flowered(vec3 base, vec2 p, float much) {
    vec4 d = drifts(p) * much;
    base = mix(base, vec3(0.50, 0.53, 0.38), 0.08 * d.x);
    base = mix(base, vec3(0.62, 0.46, 0.02), 0.08 * d.y);
    base = mix(base, vec3(0.55, 0.045, 0.02), 0.12 * d.z);
    return mix(base, vec3(0.20, 0.13, 0.42), 0.10 * d.w);
}

// From afar one looks between the blades of a slope as much as at them, and it
// is a deeper green for it.
vec3 settled(vec3 base, float far) {
    return base * mix(vec3(1.0), vec3(0.30, 0.31, 0.15), smoothstep(1.0, 40.0, far));
}

vec3 airy(vec3 light, vec3 off) {
    float far = length(off);
    vec3 dir = off / far;
    vec3 haze = sky(normalize(vec3(dir.xy, 0.03))) * vec3(0.92, 0.96, 1.0);
    return mix(haze, light, exp(-far / 3000.0));
}
