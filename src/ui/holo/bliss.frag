// The meadow of the Bliss theme. Clouds sail over it and their shadows pass
// across the hills, wind runs through the grass, and the sun comes down in
// beams.
uniform sampler2D uFar; // how far the ground is, see distant()

const float ACROSS = 0.60086;             // tan(31 degrees)
const vec2 PITCH = vec2(0.99167, 0.12880); // 7.4 degrees up

// Between the map's points, but never across the edge of a hill: there the
// distance leaps, and what is worked out from it would show as a line.
float distant(vec2 at) {
    ivec2 size = textureSize(uFar, 0);
    vec2 p = clamp(at, 0.0, 1.0) * vec2(size) - 0.5;
    ivec2 i = ivec2(floor(p));
    vec2 f = p - vec2(i);
    float near = 1.0;
    float g[4];
    for (int k = 0; k < 4; k++) {
        g[k] = texelFetch(uFar, clamp(i + ivec2(k & 1, k >> 1), ivec2(0), size - 1), 0).r;
        near = min(near, g[k]);
    }
    float sum = 0.0, all = 0.0;
    for (int k = 0; k < 4; k++) {
        float w = ((k & 1) == 1 ? f.x : 1.0 - f.x) * ((k >> 1) == 1 ? f.y : 1.0 - f.y) + 0.0001;
        w *= step(g[k], near + 0.03);
        sum += w * g[k];
        all += w;
    }
    return 2.0 * pow(1000.0, sum / all);
}

void main() {
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    vec2 at = plate(win, vec2(0.36, 0.60));

    // What is near moves by more than what is far as the eye does.
    float d = distant(at);
    vec2 on = at + vec2(sway() * 0.030 / (d + 1.5), 0.0);
    d = distant(on);
    vec2 field = way(on, ACROSS, PITCH).xy * d;
    float near = 1.0 / (1.0 + d * 0.06);

    // Gusts, and the blades that lean and come back in them.
    float gust = soft(field * vec2(0.10, 0.16) + uTime * vec2(-140.0, 55.0) * vec2(1.0, 1.0), vec2(140.0, 55.0));
    float flutter = soft(field * vec2(1.3, 1.9) + uTime * vec2(-600.0, 200.0), vec2(200.0, 200.0));
    float lean = (gust * 0.7 + flutter * 0.3 - 0.5);
    vec2 blade = on + vec2(lean * 0.0042 * near, 0.0);
    vec3 land = texture(uLand, blade).rgb;
    float there = smoothstep(0.04, 0.96, texture(uMaps, on).r);

    // Leaning over they turn their shine to the light.
    float grass = fall(110.0, 280.0, d);
    land *= 1.0 + grass * 0.34 * (smoothstep(0.35, 0.95, gust) - 0.30) * mix(0.7, 1.0, near);
    // The clouds' shadows.
    vec2 drift = field * 0.0105 + uTime * vec2(-24.0, 9.0);
    float shade = 0.68 * soft(drift, vec2(24.0, 9.0)) + 0.32 * soft(drift * 2.0 + 5.0, vec2(48.0, 18.0));
    shade = smoothstep(0.50, 0.68, shade) * grass;
    land *= mix(vec3(1.06), vec3(0.50, 0.58, 0.70), shade);

    // The higher up, the nearer the clouds and the faster they pass.
    float up = clamp((0.64 - at.y) / 0.64, 0.0, 1.0);
    vec2 flow = vec2(-0.055, 0.004) * (0.12 + up);
    vec3 sky = clouds(at + vec2(sway() * 0.0006, 0.0), flow, 8.0);
    // A deeper blue than the air of one afternoon has.
    float gray = dot(sky, vec3(0.30, 0.59, 0.11));
    float blue = clamp((sky.b - sky.r) * 2.4, 0.0, 1.0);
    sky = mix(vec3(gray), sky, 1.0 + 0.55 * blue) * mix(vec3(1.05), vec3(0.82, 0.90, 0.99), blue * (0.35 + 0.65 * up));

    vec3 color = mix(sky, land, there);
    // The sun is just out of the window, whatever its shape, at the top right.
    vec2 off = win / uRoom.y - vec2(0.93 * uRoom.x / uRoom.y, -0.16);
    float far = length(off);
    float ray = beams(off, 1.0) * fall(0.2, 2.1, far);
    float glow = exp(-2.6 * max(far - 0.10, 0.0));
    vec3 sun = vec3(1.0, 0.95, 0.80) * (0.44 * ray * mix(1.0, 0.62, there) + 0.20 * glow);
    color += sun * (1.0 - color * 0.72);
    put(color);
}
