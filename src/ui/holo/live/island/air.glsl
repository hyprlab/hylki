// The air over the island an hour before the sun is gone: the drawing and the
// ray tracing go by the same.
const vec3 SUN = vec3(0.29066, 0.95071, 0.10800);
// What is left of the sun's light on its long way in, and what falls from the
// whole sky on something level.
const vec3 SUNBEAM = vec3(9.6, 5.35, 2.45);
const vec3 SKYFALL = vec3(0.61, 0.47, 0.60);

// The sky without its clouds. Violet stays above, what lies lower turns to
// rose and then to orange, and around the sun the haze is lit up.
vec3 dome(vec3 dir) {
    float up = max(dir.z, 0.0), toward = max(dot(dir, SUN), 0.0);
    float west = 0.5 + 0.5 * dot(normalize(dir.xy + 1e-5), normalize(SUN.xy));
    west = 0.22 + 0.78 * west * west * west;
    vec3 c = mix(vec3(0.120, 0.085, 0.360), vec3(0.340, 0.130, 0.460), exp(-up * 3.0));
    c = mix(c, vec3(0.860, 0.200, 0.360), exp(-up * 5.0) * (0.45 + 0.55 * west));
    c = mix(c, vec3(1.500, 0.500, 0.110), exp(-up * 12.0) * west);
    c += vec3(1.0, 0.40, 0.13) * (0.11 * pow(toward, 9.0) + 0.70 * pow(toward, 70.0) + 2.6 * pow(toward, 900.0));
    return c;
}

// Out on the small island one sees the shaded side of whole crowns: what gets
// through one leaf there, the leaves behind it have kept.
float crowns(float far) {
    return smoothstep(170.0, 235.0, far) * (1.0 - smoothstep(420.0, 600.0, far));
}

// What a thing so far off fades into.
vec3 haze(vec3 dir) {
    float toward = max(dot(dir, SUN), 0.0);
    return mix(vec3(0.440, 0.225, 0.380), dome(normalize(vec3(dir.xy, 0.045))), 0.25 + 0.75 * pow(toward, 5.0)) * 0.92;
}

// It lies low over the water, and there is less of it higher up.
vec3 through_air(vec3 light, vec3 dir, float far, float z) {
    float thick = far / 3900.0 * (0.35 + 0.65 * exp(-max(z, 0.0) / 130.0));
    return mix(light, haze(dir), 1.0 - exp(-thick * vec3(0.90, 1.0, 1.14)));
}
