// What the ground and the grass on it have in common, so that the one
// passes into the other.
uniform highp sampler2D uHeights;
uniform highp sampler2D uLit;
uniform vec3 uField;     // where the tables begin, and how far they go

float ground(vec2 p) {
    return textureLod(uHeights, (p - uField.xy) / uField.z, 0.0).r;
}

// How much of the sun a place gets past the hills.
float sunny(vec2 p) {
    return textureLod(uLit, (p - uField.xy) / uField.z, 0.0).r;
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

// What the grass takes of the light, in broad drifts of lighter and darker
// green.
vec3 green(vec2 p) {
    float drift = 0.6 * textureLod(uBlock, vec3(p / 230.0, 0.21), 0.0).b + 0.4 * textureLod(uBlock, vec3(p / 57.0, 0.77), 0.0).a;
    float t = smoothstep(0.22, 0.80, drift);
    vec3 c = mix(vec3(0.042, 0.140, 0.010), vec3(0.095, 0.225, 0.012), t);
    return mix(c, vec3(0.165, 0.270, 0.018), smoothstep(0.55, 0.95, t) * 0.55);
}

vec3 airy(vec3 light, vec3 off) {
    float far = length(off);
    vec3 dir = off / far;
    vec3 haze = sky(normalize(vec3(dir.xy, 0.03))) * vec3(0.92, 0.96, 1.0);
    return mix(haze, light, exp(-far / 2600.0));
}
