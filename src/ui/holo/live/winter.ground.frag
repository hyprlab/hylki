// The snow on the ground: soft, wavy where the wind went over it, and with
// every grain of it a crystal.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how deep a foot went in, how much sun gets down there, how open it is,
                         // and on the ice 1 and more, 2 at its edge
uniform float uDown;     // -1 in what the creek shows of it all

void main() {
    // The creek does not show its own bed.
    if (uDown < 0.0 && vAt.z < 0.0) discard;
    vec3 off = vAt - uEye;
    float far = length(off), near = smoothstep(20.0, 3.0, far);
    vec3 dir = off / far, n = normalize(vFaces);
    // Fine waves across the wind, and grains.
    vec2 w = turn(0.5) * vAt.xy;
    vec2 wave = grain(vec3(w * vec2(0.55, 1.9), 0.3)).ga - 0.45, small = grain(vec3(w * vec2(2.3, 5.2), 0.7)).ga - 0.45;
    n = normalize(n + near * vec3(0.17 * wave + 0.10 * small, 0.0) + 0.10 * near * (grain(vAt * 14.0).gar - vec3(0.45)));
    // Lumps where some fell from the boughs, and where the snow broke.
    float lumps = smoothstep(0.60, 0.74, grain(vec3(vAt.xy * 1.9, 0.5)).g) * (1.0 - vTint.z) + 0.8 * vTint.x;
    n = normalize(n + lumps * 0.9 * (grain(vAt * 5.5).gar - vec3(0.45)) * near);
    vec2 sunny = sun_at(vAt, 0.090, 16);
    float sun = sunny.x * vTint.y, through = sunny.y * mix(1.0, vTint.y, 0.5);
    float open = vTint.z * (1.0 - 0.55 * vTint.x) * beside_birds(vAt, n);
    vec3 light = snowy(n, dir, open, sun, through * 0.55);
    light += crystals(vAt, dir, far, sun);
    light *= trodden_by_birds(birds_trod(vAt.xy, dFdx(vAt.xy), dFdy(vAt.xy)));
    // Needles and scales of cones the trees let fall.
    vec2 q = vAt.xy * 17.0, cell = floor(q), h = hash2(cell);
    vec2 d = turn(h.x * TAU) * (fract(q) - 0.3 - 0.4 * h);
    float litter = smoothstep(0.045, 0.02, abs(d.y)) * step(abs(d.x), 0.06 + 0.12 * h.y) * step(0.90 + 0.10 * smoothstep(0.55, 0.85, vTint.z), hash(cell + 2.2)) * smoothstep(13.0, 6.0, far);
    light = mix(light, light * vec3(0.16, 0.11, 0.08), litter * 0.85);
    // Down at the creek there is gravel, dark with water, and snow that has
    // soaked it up before that.
    vec3 coarse = grain(vAt * 3.1).gar;
    float soaked = smoothstep(0.085, 0.030, vAt.z) * step(vTint.w, 0.5), bed = smoothstep(0.018, -0.030, vAt.z + 0.05 * (coarse.x - 0.5));
    light *= mix(vec3(1.0), vec3(0.50, 0.58, 0.66), soaked);
    if (bed > 0.0) {
        vec3 fine = grain(vAt * 11.0).gar, sand = mix(vec3(0.030, 0.026, 0.021), vec3(0.165, 0.140, 0.108), smoothstep(0.25, 0.75, 0.5 * fine.x + 0.5 * coarse.x));
        n = normalize(n + 1.2 * (fine - 0.45) + 0.8 * (coarse - 0.45));
        light = mix(light, sand * (SUNLIGHT * uBright * sun * max(dot(n, SUN), 0.0) + around(n) * open), bed);
    }
    if (vTint.w > 0.5) {
        // Ice is clear over the dark at its edge, white with air and frost
        // where it is on land, and dusted with snow here and there.
        vec3 wide = grain(vAt * 0.75).gar, thin = grain(vAt * 3.7 + 0.3).gar;
        float to = vTint.w - 1.0, white = clamp(0.95 - 1.15 * to + 0.9 * (wide.x - 0.45) + 0.5 * (thin.x - 0.45), 0.0, 1.0);
        vec3 up = normalize(vec3(0.10 * (thin.xy - 0.45), 1.0));
        vec3 clear = mix(vec3(0.045, 0.062, 0.070), vec3(0.34, 0.40, 0.46), white) * (SUNLIGHT * uBright * sun * SUN.z + around(up));
        clear = mix(clear, beyond(reflect(dir, up), uBright) * 0.6, 0.04 + 0.60 * pow(1.0 - clamp(-dot(up, dir), 0.0, 1.0), 5.0));
        light = mix(clear, light, smoothstep(0.50, 0.62, wide.y + 0.45 * (0.55 - to) + 0.25 * (thin.x - 0.4)));
    }
    oColor = vec4(filmed(airy(light, off)), 1.0);
}
