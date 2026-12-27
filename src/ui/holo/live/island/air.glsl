// The air over the island an hour before the sun is gone: the drawing and the
// ray tracing go by the same.
const vec3 SUN = vec3(0.29066, 0.95071, 0.10800);
// What is left of the sun's light on its long way in, and what falls from the
// whole sky on something level.
const vec3 SUNBEAM = vec3(9.6, 5.35, 2.45);
const vec3 SKYFALL = vec3(0.60, 0.50, 0.58);

// The sky without its clouds. The blue stays above, what lies lower has lost
// it, and around the sun the haze is lit up.
vec3 dome(vec3 dir) {
    float up = max(dir.z, 0.0), toward = max(dot(dir, SUN), 0.0);
    float west = 0.5 + 0.5 * dot(normalize(dir.xy + 1e-5), normalize(SUN.xy));
    west = 0.22 + 0.78 * west * west * west;
    vec3 c = mix(vec3(0.105, 0.165, 0.400), vec3(0.330, 0.315, 0.560), exp(-up * 3.2));
    c = mix(c, vec3(0.860, 0.480, 0.500), exp(-up * 7.0) * (0.35 + 0.65 * west));
    c = mix(c, vec3(1.900, 0.900, 0.330), exp(-up * 14.0) * west);
    c += vec3(1.0, 0.56, 0.24) * (0.30 * pow(toward, 9.0) + 0.95 * pow(toward, 70.0) + 2.6 * pow(toward, 900.0));
    return c;
}

// What a thing so far off fades into.
vec3 haze(vec3 dir) {
    float toward = max(dot(dir, SUN), 0.0);
    return mix(vec3(0.480, 0.330, 0.430), dome(normalize(vec3(dir.xy, 0.045))), 0.25 + 0.75 * pow(toward, 5.0)) * 0.92;
}

// It lies low over the water, and there is less of it higher up.
vec3 through_air(vec3 light, vec3 dir, float far, float z) {
    float thick = far / 3900.0 * (0.35 + 0.65 * exp(-max(z, 0.0) / 130.0));
    return mix(light, haze(dir), 1.0 - exp(-thick * vec3(0.90, 1.0, 1.14)));
}
