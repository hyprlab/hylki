// Light in the water. It loses its red first, and all that is far is blue.
const vec3 LIGHT = vec3(0.22, 0.38, 0.898);
const float LOW = -20.0;

vec3 blue(vec3 dir) {
    float up = dir.z;
    vec3 c = mix(vec3(0.004, 0.050, 0.150), vec3(0.012, 0.215, 0.400), smoothstep(-0.55, 0.12, up));
    c = mix(c, vec3(0.030, 0.430, 0.590), smoothstep(0.02, 0.58, up));
    // Brighter toward the sun.
    float toward = max(dot(normalize(vec3(dir.xy, 0.0) + 1e-4), normalize(vec3(LIGHT.xy, 0.0))), 0.0);
    return c * (0.68 + 0.50 * pow(toward, 3.0));
}

vec3 watery(vec3 light, vec3 off) {
    float far = length(off);
    vec3 left = exp(-far * vec3(0.074, 0.030, 0.024));
    return light * left + blue(off / far) * (1.0 - exp(-pow(far / 15.0, 1.45)));
}

// The light the waves throw on a place.
float caught(vec3 p) {
    vec2 on = p.xy - LIGHT.xy / LIGHT.z * p.z;
    float some = net(mod(on * 0.95, TAU) - 250.0, 0.50 * uSecs + 23.0);
    return min(some, 1.7) * smoothstep(26.0, 6.0, length(p - uEye));
}
