// Corals, sponges, rock and sand.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how young it is there, 1 for a fan, where on it
in float vHue;

vec3 living(float hue, float tone) {
    vec3 dark, light;
    if (hue < 1.0) { dark = vec3(0.72, 0.090, 0.040); light = vec3(1.00, 0.42, 0.12); }
    else if (hue < 2.0) { dark = vec3(0.260, 0.060, 0.520); light = vec3(0.700, 0.300, 0.920); }
    else if (hue < 3.0) { dark = vec3(0.560, 0.280, 0.020); light = vec3(1.00, 0.740, 0.130); }
    else if (hue < 4.0) { dark = vec3(0.050, 0.180, 0.620); light = vec3(0.220, 0.560, 1.00); }
    else if (hue < 5.0) { dark = vec3(0.780, 0.110, 0.300); light = vec3(1.00, 0.480, 0.600); }
    else if (hue < 6.0) { dark = vec3(0.070, 0.060, 0.070); light = vec3(0.250, 0.190, 0.190); }
    else if (hue < 7.0) { dark = vec3(0.060, 0.340, 0.260); light = vec3(0.420, 0.880, 0.520); }
    else { dark = vec3(0.620, 0.030, 0.360); light = vec3(1.00, 0.230, 0.640); }
    return mix(dark, light, tone);
}

void main() {
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    if (dot(n, dir) > 0.0) n = -n;
    float fine = block(vAt * 0.77).g, small = block(vAt * 2.9).g;
    vec3 base;
    float through = 0.0, fan = 0.0;
    if (vHue < 0.0) {
        float lie = block(vec3(vAt.xy / 9.0, 0.3)).b;
        float ripple = sin(vAt.y * 9.0 + 2.2 * sin(vAt.x * 1.3) + 9.0 * lie);
        vec3 sand = mix(vec3(0.62, 0.55, 0.42), vec3(0.92, 0.87, 0.72), clamp(0.5 + 0.25 * ripple + 0.5 * (fine - 0.5), 0.0, 1.0));
        // Rock where it is steep, and what grows on that is a crust of color.
        vec3 crust = mix(living(5.0, fine), living(floor(8.0 * block(vAt * 0.16).b), small), smoothstep(0.42, 0.68, block(vAt * 0.33 + 0.4).b) * 0.75);
        base = mix(crust, sand, smoothstep(0.80, 0.94, n.z) * smoothstep(-8.3, -9.2, vAt.z));
        n = normalize(n + 0.5 * (block(vAt * 1.3).gag - 0.45));
    } else {
        if (vTint.y > 0.5) {
            // A fan: ribs that part again and again, and a net between them.
            float a = vTint.z * 1.15, r = vTint.w;
            float swing = 0.055 * sin(r * 6.0 + vHue * 20.0) + 0.020 * sin(r * 17.0 + a * 23.0) + 0.05 * (block(vec3(a * 0.5, r * 0.5, vHue)).b - 0.5);
            float many = r < 0.25 ? 9.0 : r < 0.5 ? 18.0 : 36.0;
            float rib = abs(fract((a + swing * r) * many * 0.5) - 0.5) / (many * 0.5) * max(r, 0.08);
            vec2 mesh = abs(fract(vec2(a * r * 78.0 + r * 15.0 + 2.0 * fine, r * 78.0 - a * r * 28.0 + 2.0 * small)) - 0.5);
            float far = length(off);
            float open = min(mesh.x, mesh.y);
            float strand = 0.0135 * (1.15 - 0.75 * r);
            if (rib > strand && open > 0.17 + 0.014 * far && far < 20.0) discard;
            // The ribs stand out from what hangs between them.
            fan = smoothstep(strand * 1.6, strand * 0.5, rib);
            through = 0.55;
        }
        float tone = clamp(fract(vHue) * 0.45 + 0.70 * (fine - 0.35) + 0.45 * vTint.w * (1.0 - vTint.y), 0.0, 1.0);
        base = living(vHue, tone) * (0.22 + 0.86 * vTint.x * vTint.x) * (0.80 + 0.4 * small);
        base *= vTint.y > 0.5 ? 0.62 + 0.75 * fan : 1.0;
    }
    float sun = sun_at(vAt + vec3(0.0, 0.0, 0.05)), waves = caught(vAt);
    float faces = max(dot(n, LIGHT), 0.0);
    vec3 light = base * (vec3(1.55, 1.62, 1.45) * (faces + through * 0.6) * sun * (0.52 + 1.25 * waves) + vec3(0.24, 0.42, 0.52) * (0.55 + 0.45 * n.z) * (0.35 + 0.65 * sun));
    // Near by there is light enough for all colors.
    light += base * vec3(0.52, 0.40, 0.36) * (0.25 + 0.75 * max(-dot(n, dir), 0.0)) * exp(-length(off) * 0.11);
    // The sand throws some back up.
    light += base * vec3(0.20, 0.27, 0.27) * max(-n.z, 0.0);
    oColor = vec4(shown(watery(light, off)), 1.0);
}
