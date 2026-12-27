// The sky as it is kept: two maps of it that were marched at two moments,
// each moved on by the wind to now.
uniform highp sampler2D uSkyWas;
uniform highp sampler2D uSkyNow;
uniform float uSkyMix;
uniform vec2 uSkyAge;    // how many seconds ago either was
const vec2 SPAN = vec2(1.25, 0.95);
const vec2 WIND = vec2(4.2, -1.6);
const float BASE = 1900.0, TOP = 3000.0;

vec2 on_map(vec3 dir) {
    float up = asin(clamp(dir.z, 0.0, 1.0));
    // Finest over the horizon, where most of it is.
    float v = sqrt(up / SPAN.y);
    return vec2(0.5 + 0.5 * atan(dir.x, dir.y) / SPAN.x, 1.0 - abs(1.0 - v));
}

vec4 of_map(highp sampler2D map, vec3 dir, float age, float soft) {
    vec2 p = dir.xy / max(dir.z, 0.02) - WIND * age / BASE;
    return textureLod(map, on_map(normalize(vec3(p, 1.0))), soft);
}

// The clouds one way: their light, and how much they cover.
vec4 clouds(vec3 dir, float soft) {
    dir.z = max(dir.z, 0.004);
    return mix(of_map(uSkyWas, dir, uSkyAge.x, soft), of_map(uSkyNow, dir, uSkyAge.y, soft), uSkyMix);
}

vec3 sky(vec3 dir, float soft) {
    vec4 c = clouds(dir, soft);
    return dome(dir) * (1.0 - c.a) + c.rgb;
}
