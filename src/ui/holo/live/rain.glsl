// The light of a day under low clouds.
vec3 gray(vec3 dir) {
    float up = clamp(dir.z * 2.2, 0.0, 1.0);
    vec3 c = mix(vec3(0.30, 0.47, 0.64), vec3(0.055, 0.125, 0.25), pow(up, 0.6));
    vec2 p = dir.xy / (dir.z + 0.16);
    float swell = block(vec3(p * 0.13 + vec2(0.0024, 0.0010) * uSecs, 0.0012 * uSecs)).b * 0.65
                + block(vec3(p * 0.37 + vec2(0.0046, 0.0012) * uSecs, 0.4)).b * 0.35;
    c *= 0.70 + 0.62 * smoothstep(0.25, 0.80, swell);
    // It is lighter where the valley opens.
    return c + vec3(0.27, 0.33, 0.35) * exp(-pow((dir.x + 0.05) * 3.4, 2.0) - max(dir.z, 0.0) * 7.0);
}
