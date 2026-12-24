// The night over the city, lit by it from below.
vec3 night(vec3 dir) {
    float up = max(dir.z, 0.0);
    vec3 c = mix(vec3(0.120, 0.070, 0.175), vec3(0.010, 0.018, 0.062), smoothstep(0.02, 0.50, up));
    c += vec3(0.20, 0.085, 0.115) * exp(-up * 7.0) * (0.75 + 0.25 * cos(dir.x * 3.0));
    // Low clouds with the city's light on them.
    vec2 p = dir.xy / (up + 0.10);
    float swell = 0.62 * block(vec3(p * 0.085 + vec2(0.0018, 0.0006) * uSecs, 0.2 + 0.0008 * uSecs)).b
                + 0.38 * block(vec3(p * 0.26 + vec2(0.0030, 0.0008) * uSecs, 0.6)).b;
    float cloud = smoothstep(0.46, 0.80, swell) * smoothstep(0.03, 0.16, up);
    return c + mix(vec3(0.155, 0.075, 0.130), vec3(0.040, 0.050, 0.110), smoothstep(0.1, 0.5, up)) * cloud;
}

// What the air does to a light that comes from far.
vec3 airy(vec3 light, float far, float z) {
    float gone = 1.0 - exp(-far / 4200.0 * (0.55 + exp(-max(z, 0.0) / 130.0)));
    return mix(light, vec3(0.105, 0.066, 0.150) + vec3(0.13, 0.055, 0.075) * exp(-max(z, 0.0) / 120.0), gone);
}
