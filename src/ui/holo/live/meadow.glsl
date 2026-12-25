// What the ground and all that grows on it have in common, so that the one
// passes into the other.
uniform highp sampler2D uHeights;
uniform highp sampler2D uLit;
uniform vec3 uField;     // where the tables begin, and how far they go

float ground(vec2 p) {
    return textureLod(uHeights, (p - uField.xy) / uField.z, 0.0).r;
}

// How much of the sun a place gets past the hills and the trees.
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

// Gusts that run over the grass, 0 to 1.
float gust(vec2 p) {
    vec2 on = p - vec2(5.2, 1.9) * uSecs;
    float broad = textureLod(uBlock, vec3(on / 88.0, 0.11), 0.0).b;
    float fine = textureLod(uBlock, vec3((on - vec2(1.1, 0.7) * uSecs) / 31.0, 0.63), 0.0).a;
    return smoothstep(0.34, 0.86, 0.65 * broad + 0.35 * fine);
}

// The middle of the track; meadow.rs has it too.
float track_at(float y) {
    float bend = (y - 62.0) / 38.0;
    return -3.0 - 15.0 * exp(-bend * bend);
}

// How bare a place is where wheels have gone, and how much it is trodden.
vec2 track(vec2 p) {
    float along = track_at(p.y + 0.5) - track_at(p.y - 0.5);
    float off = abs(p.x - track_at(p.y)) / sqrt(1.0 + along * along);
    if (off > 3.0) return vec2(0.0);
    float ragged = textureLod(uBlock, vec3(p / 2.7, 0.85), 0.0).g - 0.45;
    float rut = 1.0 - smoothstep(0.10, 0.34, abs(off - 0.72) + 0.34 * ragged);
    return vec2(rut, 1.0 - smoothstep(0.85, 1.75, off + 0.5 * ragged));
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
    vec3 c = mix(vec3(0.036, 0.112, 0.013), vec3(0.092, 0.198, 0.017), t);
    c = mix(c, vec3(0.148, 0.225, 0.030), 0.75 * smoothstep(0.50, 0.70, spots.b));
    c = mix(c, vec3(0.026, 0.092, 0.022), 0.60 * smoothstep(0.52, 0.68, spots.a));
    return mix(c, vec3(0.138, 0.190, 0.030), 0.36 * rank(p));
}

// Where flowers stand in drifts: white, yellow, red and violet ones.
vec4 drifts(vec2 p) {
    vec4 a = textureLod(uBlock, vec3(p / 63.0, 0.15), 0.0), b = textureLod(uBlock, vec3(p / 49.0, 0.71), 0.0);
    vec4 fine = textureLod(uBlock, vec3(p / 9.0, 0.44), 0.0);
    vec4 d = vec4(a.b, a.a, b.b, b.a) + 0.16 * (fine.baba - 0.5);
    return smoothstep(vec4(0.43, 0.42, 0.53, 0.48), vec4(0.63, 0.63, 0.70, 0.67), d) * (1.0 - track(p).y);
}

// What they do to the color of a slope too far off to see any one of them.
vec3 flowered(vec3 base, vec2 p, float much) {
    vec4 d = drifts(p) * much;
    base = mix(base, vec3(0.50, 0.53, 0.38), 0.13 * d.x);
    base = mix(base, vec3(0.62, 0.46, 0.02), 0.26 * d.y);
    base = mix(base, vec3(0.55, 0.045, 0.02), 0.17 * d.z);
    return mix(base, vec3(0.20, 0.13, 0.42), 0.10 * d.w);
}

vec3 airy(vec3 light, vec3 off) {
    float far = length(off);
    vec3 dir = off / far;
    vec3 haze = sky(normalize(vec3(dir.xy, 0.03))) * vec3(0.92, 0.96, 1.0);
    return mix(haze, light, exp(-far / 3000.0));
}
