// The light under the leaves: soft, green, and all from above.
const vec3 SKYLIGHT = vec3(1.30, 1.52, 1.38);
// The light falls in from ahead, a little from the right.
const vec3 LIGHT = vec3(0.20, 0.42, 0.885);
const float LOW = -1.0;

vec3 mist(vec3 dir) {
    float up = clamp(dir.z * 1.5 + 0.1, 0.0, 1.0);
    vec3 c = mix(vec3(0.095, 0.215, 0.150), vec3(0.50, 0.76, 0.56), up);
    float open = exp(-pow((dir.x - 0.05) * 2.6, 2.0));
    return c * (0.42 + 0.78 * open);
}

vec3 airy(vec3 light, vec3 off) {
    float far = length(off);
    vec3 dir = off / far;
    float drift = 0.75 + 0.6 * block(vec3((uEye + off).xy * 0.045 + vec2(0.006, 0.003) * uSecs, 0.004 * uSecs)).b;
    float gone = 1.0 - exp(-pow(far / 19.0, 2.1) * drift);
    return mix(light, mist(dir), gone);
}

// How open the forest is there: over the brook, and higher up.
float open_at(vec3 p) {
    float brook = 0.55 * sin(p.y * 0.36 + 0.4) + 0.05 * p.y;
    float off = max(abs(p.x - brook) - 1.3, 0.0);
    return mix(exp(-off / 2.7), 1.0, smoothstep(0.4, 5.5, p.z) * 0.6);
}

// What a wet thing mirrors: the bright gap in the leaves, or the green.
vec3 around(vec3 way, float open) {
    float gap = smoothstep(0.42, 0.93, dot(way, normalize(vec3(0.10, 0.45, 0.88))) + 0.25 * (block(way * 0.9).g - 0.5));
    return mix(vec3(0.020, 0.050, 0.026), vec3(1.75, 2.05, 1.90), gap * (0.25 + 0.75 * open));
}
