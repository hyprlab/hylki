// What the land and the lights in the sky of the north have in common.
const vec3 MOON = vec3(0.66, -0.35, 0.66);

// The northern light along a direction: curtains that hang from high up,
// folded and drifting.
vec3 curtains(vec3 dir, float secs, int steps, float shift) {
    vec3 sum = vec3(0.0);
    if (dir.z < 0.012) return sum;
    for (int i = 0; i < steps; i++) {
        float h = (float(i) + shift) / float(steps);
        // Seen on sheets one over the other, the lowest sharp.
        vec2 p = dir.xy / (dir.z + 0.10) * (1.0 + 0.95 * h);
        p.x += 0.25 * p.y;
        vec2 warp = vec2(textureLod(uBlock, vec3(p * 0.045, 0.0021 * secs), 0.0).b, textureLod(uBlock, vec3(p * 0.045 + 0.41, 0.0024 * secs + 0.3), 0.0).b) - 0.5;
        vec2 q = p + warp * 2.2;
        float fold = 0.0;
        for (int k = 0; k < 3; k++) {
            float n = float(k);
            // Each hangs in folds, and those in smaller ones.
            float line = q.y - 2.05 - 1.75 * n - 0.55 * q.x * (1.0 - n)
                + 0.62 * sin(q.x * 1.25 + 0.050 * secs + 2.1 * n)
                + 0.22 * sin(q.x * 3.10 - 0.071 * secs + 1.7 * n)
                + 0.075 * sin(q.x * 8.3 + 0.11 * secs + n);
            float near = exp(-abs(line) * (line < 0.0 ? 26.0 : 11.0));
            float some = smoothstep(0.26, 0.60, textureLod(uBlock, vec3(q.x * 0.060 + 0.006 * secs + 0.33 * n, 0.13 + 0.4 * n, 0.004 * secs), 0.0).b);
            fold += (near + 0.10 * exp(-abs(line) * 2.2)) * (0.12 + 0.88 * some) * (1.0 - 0.22 * n);
        }
        // Rays stand in it, and run along it.
        float rays = textureLod(uBlock, vec3(q.x * 1.3 + 0.013 * secs, 0.37, 0.011 * secs), 0.0).a;
        float fine = textureLod(uBlock, vec3(q.x * 4.3 - 0.021 * secs, 0.7, 0.2), 0.0).a;
        rays = 0.22 + 1.9 * smoothstep(0.30, 0.78, rays) * (0.35 + 1.1 * smoothstep(0.25, 0.75, fine));
        float body = smoothstep(0.0, 0.07, h) * exp(-h * 2.7);
        vec3 hue = mix(vec3(0.10, 1.0, 0.42), vec3(0.08, 0.72, 0.72), smoothstep(0.10, 0.38, h));
        hue = mix(hue, vec3(0.62, 0.16, 0.86), smoothstep(0.30, 0.75, h));
        hue = mix(vec3(0.95, 0.26, 0.55), hue, smoothstep(0.0, 0.055, h));
        sum += hue * fold * rays * body;
    }
    return sum * 15.0 / float(steps) * smoothstep(0.012, 0.16, dir.z);
}
