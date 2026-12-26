// What the water itself does with light: the drawing and the ray tracing go
// by the same.
const vec3 SUN = vec3(0.235, 0.355, 0.9048);

// How much light is left after a way through it. Red goes first.
vec3 left_after(float far) {
    return exp(-far * vec3(0.088, 0.027, 0.019));
}

// What comes down from the sun at a depth, before the waves gather it.
vec3 sunlight(float z) {
    return vec3(8.60, 7.90, 6.70) * exp(min(z, 0.0) * vec3(0.078, 0.022, 0.016));
}

// The open water one looks into, one way: day above, night below, and a glow
// around the sun.
vec3 open_water(vec3 dir, float z) {
    float up = dir.z;
    vec3 c = mix(vec3(0.0025, 0.0170, 0.0520), vec3(0.0060, 0.0760, 0.1980), smoothstep(-0.75, 0.05, up));
    c = mix(c, vec3(0.0180, 0.2100, 0.4100), smoothstep(-0.05, 0.62, up));
    c = mix(c, vec3(0.2000, 0.7200, 0.9800), smoothstep(0.45, 1.0, up));
    float toward = max(dot(dir, SUN), 0.0);
    c += vec3(0.020, 0.110, 0.150) * pow(toward, 6.0) + vec3(0.150, 0.300, 0.290) * pow(toward, 28.0);
    return c * exp(0.045 * (z + 6.0));
}

// Something seen through `far` meters of it.
vec3 through_water(vec3 light, vec3 dir, float far, float z) {
    vec3 veil = 1.0 - exp(-far * (1.0 + 0.030 * far) * vec3(0.036, 0.032, 0.032));
    return light * left_after(far) + open_water(dir, z) * veil;
}
