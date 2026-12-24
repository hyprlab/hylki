// The coats of all that swims.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
flat in int vCoat;
in vec3 vOn;
uniform int uKind;

float bar(float x, float at, float wide) {
    return smoothstep(wide, wide * 0.72, abs(x - at));
}

void main() {
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    if (dot(n, dir) > 0.0) n = -n;
    float x = vOn.x, z = vOn.z, part = vTint.x, waves = caught(vAt);
    vec3 base = vec3(0.5);
    float gloss = 0.10, cover = 1.0;
    if (uKind <= 1) {
        bool fin = part > 0.5;
        float ray = fin ? 0.80 + 0.35 * abs(fract(vTint.y * 13.0) - 0.5) : 1.0;
        if (vCoat == 0) {
            base = mix(vec3(1.0, 0.30, 0.035), vec3(1.0, 0.52, 0.20), smoothstep(0.02, -0.12, z));
            if (fin) base = vec3(1.0, 0.42, 0.16);
        } else if (vCoat == 1) {
            base = mix(vec3(0.92, 0.10, 0.42), vec3(1.0, 0.52, 0.28), smoothstep(0.06, -0.30, x));
            if (fin) base = vec3(0.78, 0.18, 0.72);
        } else if (vCoat == 2) {
            base = mix(vec3(0.66, 0.74, 0.80), vec3(0.13, 0.24, 0.34), smoothstep(0.03, 0.11, z));
            if (fin) base = vec3(0.52, 0.56, 0.38);
            gloss = 0.75;
        } else if (vCoat == 3) {
            base = vec3(0.025, 0.115, 0.86);
            float dark = max(bar(z - 0.13 + 0.5 * x * x, 0.02, 0.065) * step(-0.24, x), bar(length(vec2(x + 0.02, (z - 0.03) * 1.4)), 0.17, 0.035) * step(-0.02, z));
            base = mix(base, vec3(0.010, 0.012, 0.045), dark);
            if (part == 1.0) base = vec3(1.0, 0.74, 0.04);
            else if (fin) base = vec3(0.020, 0.060, 0.50);
        } else if (vCoat == 4) {
            base = mix(vec3(1.0, 0.72, 0.02), vec3(1.0, 0.86, 0.12), smoothstep(-0.2, 0.2, z));
            gloss = 0.05;
        } else if (vCoat == 5) {
            base = vec3(0.92, 0.92, 0.84);
            float dark = max(bar(x + 0.25 * z, 0.30, 0.045), max(bar(x + 0.30 * z, 0.08, 0.040), bar(x + 0.35 * z, -0.12, 0.045)));
            base = mix(base, vec3(0.020, 0.018, 0.022), dark);
            base = mix(base, vec3(1.0, 0.68, 0.03), max(smoothstep(-0.16, -0.24, x), fin ? 0.85 : 0.0));
        } else {
            base = mix(vec3(0.10, 0.62, 0.48), vec3(0.55, 0.92, 0.62), smoothstep(0.06, -0.08, z));
            if (fin) base = vec3(0.20, 0.55, 0.60);
        }
        base *= ray;
        if (!fin) {
            // Scales, the slit of its gill and an eye.
            vec2 q = vec2(x * 34.0, z * 34.0 + 0.5 * mod(floor(x * 34.0), 2.0));
            float near = smoothstep(9.0, 4.0, length(off));
            base *= 1.0 - 0.16 * near * smoothstep(0.30, 0.52, length(fract(q) - 0.5));
            base *= 1.0 - 0.35 * bar(x - 0.35 * z * z * 6.0, 0.235, 0.012);
            float eye = length(vec2(x - 0.375, z - 0.035));
            base = mix(base, vec3(0.90, 0.86, 0.70), smoothstep(0.036, 0.030, eye));
            base = mix(base, vec3(0.008), smoothstep(0.023, 0.018, eye));
        }
    } else if (uKind == 2) {
        base = mix(vec3(0.66, 0.70, 0.70), vec3(0.150, 0.195, 0.225), smoothstep(-0.018, 0.020, z + 0.02 * sin(x * 21.0)));
        if (part > 0.5) base = mix(vec3(0.16, 0.20, 0.23), vec3(0.030, 0.036, 0.042), smoothstep(0.62, 0.92, vTint.z));
        else {
            float eye = length(vec2(x - 0.425, z - 0.012));
            base = mix(base, vec3(0.006), smoothstep(0.011, 0.008, eye));
            for (int i = 0; i < 4; i++) base *= 1.0 - 0.45 * bar(x + 0.2 * z, 0.27 - 0.020 * float(i), 0.0035) * step(abs(z), 0.036);
        }
        gloss = 0.08;
    } else if (uKind == 3) {
        if (part == 0.0) {
            // Plates down the back and to both sides of them.
            vec2 q = vTint.yz * vec2(1.9, 1.6);
            q.x += 0.5 * step(0.55, abs(q.y));
            vec2 f = fract(q + vec2(0.0, 0.5)) - 0.5, cell = floor(q + vec2(0.0, 0.5));
            float seam = 0.5 - max(abs(f.x), abs(f.y));
            float rays = 0.5 + 0.5 * sin(atan(f.y, f.x) * 11.0 + 9.0 * hash(cell));
            base = mix(vec3(0.115, 0.060, 0.022), vec3(0.430, 0.250, 0.075), rays * smoothstep(0.0, 0.28, length(f)));
            base = mix(vec3(0.62, 0.52, 0.27), base, smoothstep(0.015, 0.055, seam));
            if (z < 0.0) base = vec3(0.78, 0.70, 0.46);
        } else {
            vec2 q = vOn.xy * 17.0, cell = floor(q);
            float d = length(fract(q) - 0.5 + 0.25 * (hash2(cell) - 0.5));
            base = mix(vec3(0.170, 0.135, 0.070), vec3(0.72, 0.64, 0.38), smoothstep(0.34, 0.50, d));
            float eye = length(vOn - vec3(0.655, sign(vOn.y) * 0.072, 0.025));
            base = mix(base, vec3(0.008), smoothstep(0.024, 0.017, eye));
        }
        gloss = 0.12;
    } else if (uKind == 4) {
        base = vec3(0.030, 0.042, 0.058);
        if (part == 0.0) {
            float shoulder = smoothstep(0.17, 0.05, abs(abs(vTint.y) - 0.24 - 0.10 * vTint.z)) * smoothstep(0.52, 0.22, vTint.z) * step(0.10, abs(vTint.y));
            if (vFaces.z > -0.05) base = mix(base, vec3(0.50, 0.56, 0.60), 0.75 * shoulder);
            else {
                base = mix(vec3(0.80, 0.84, 0.84), base, smoothstep(0.50, 0.95, vTint.w + 0.25 * smoothstep(0.7, 1.0, vTint.z)));
                for (int i = 0; i < 5; i++) base *= 1.0 - 0.7 * bar(vTint.z, 0.26 + 0.045 * float(i), 0.008) * bar(abs(vTint.y), 0.12, 0.055);
            }
        }
        gloss = 0.10;
    } else {
        float rim = pow(1.0 - abs(dot(n, dir)), 1.8);
        if (part == 0.0) {
            float rib = pow(abs(cos(vTint.y * TAU * 8.0)), 9.0), inner = 0.5 + 0.5 * cos(vTint.y * TAU * 4.0);
            base = mix(vec3(0.95, 0.42, 0.78), vec3(0.45, 0.50, 1.0), vTint.z);
            cover = 0.10 + 0.52 * rim + 0.16 * rib * vTint.z + 0.30 * smoothstep(0.35, 0.0, abs(vTint.z - 0.34)) * smoothstep(0.35, 0.8, inner) + 0.25 * smoothstep(0.93, 1.0, vTint.z);
        } else if (part == 3.0) {
            base = vec3(1.0, 0.66, 0.86);
            cover = 0.42 * (1.0 - vTint.y * 0.6);
        } else {
            base = vec3(0.86, 0.66, 1.0);
            cover = 0.38 * (1.0 - vTint.z);
        }
        // It holds the light it is in.
        vec3 light = base * (vec3(0.80, 0.95, 1.05) + 0.55 * waves);
        float far = length(off), left = exp(-far * 0.05);
        cover *= left;
        oColor = vec4(shown(watery(light, off)) * cover, cover);
        return;
    }
    float faces = max(dot(n, LIGHT), 0.0);
    vec3 light = base * (vec3(1.45, 1.52, 1.38) * faces * (0.55 + 1.15 * waves) + vec3(0.30, 0.47, 0.56) * (0.62 + 0.38 * n.z));
    light += base * vec3(0.46, 0.38, 0.34) * max(-dot(n, dir), 0.0) * exp(-length(off) * 0.10);
    vec3 way = reflect(dir, n);
    light += gloss * (blue(way) * 1.3 + vec3(1.3, 1.5, 1.4) * pow(max(dot(way, LIGHT), 0.0), 24.0));
    oColor = vec4(shown(watery(light, off)), 1.0);
}
