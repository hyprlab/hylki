// Needles, wood, stone and straw, and the snow on all of it. What of them is
// there at all winter.cover.frag has said already.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vHere;
in vec2 vOwn;

vec3 bent(vec3 n, vec3 p, float much) {
    return normalize(n + much * (grain(p).gar + 0.55 * grain(p * 2.9 + 0.3).rga - vec3(0.70)));
}

// Cells of all sizes: how far it is to the next seam.
float cells(vec2 p) {
    vec2 at = floor(p), f = fract(p);
    float one = 9.0, two = 9.0;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 g = vec2(i, j);
        float d = length(g + 0.15 + 0.7 * hash2(at + g) - f);
        if (d < one) { two = one; one = d; } else two = min(two, d);
    }
    return two - one;
}

vec3 bump(vec3 n, float high) {
    vec3 px = dFdx(vAt), py = dFdy(vAt), a = cross(py, n), b = cross(n, px);
    float all = dot(px, a);
    vec3 lean = sign(all) * (dFdx(high) * a + dFdy(high) * b);
    return normalize(abs(all) * n - clamp(lean, -abs(all) * 1.4, abs(all) * 1.4));
}

void main() {
    int kind = int(vTint.x);
    float open = fract(vTint.x) / 0.9, v = vTint.y, which = vTint.z, along = vTint.w;
    vec3 off = vAt - uEye;
    float far = length(off), near = smoothstep(16.0, 4.0, far);
    vec3 dir = off / far, n = normalize(vFaces);
    // Only what is a sheet has a back: at the rim of a thin round thing a
    // point may face away by no more than chance.
    if (dot(n, dir) > 0.0 && (kind == NEEDLE || kind == SPRAY || kind == STRAW || kind == LEAF)) n = -n;
    vec2 sunny = sun_at(vAt, 0.022, 8);
    float fine = grain(vHere * 2.7).g, sun = sunny.x, through = 0.0;
    vec3 light, base;
    if (kind == SNOW) {
        if (dot(n, dir) > 0.15) n = -n;
        n = bent(n, vHere * 1.45, 0.36);
        n = bent(n, vHere * 6.1, 0.14 * near);
        light = snowy(n, dir, open, sun, sunny.y) + crystals(vAt, dir, far, sun) * max(n.z, 0.0);
    } else {
        float faces_ = 0.0, frost = 0.0, high = 0.0, wet = 0.0;
        if (kind == NEEDLE || kind == SPRAY) {
            float old = hash(vec2(which * 91.0, vOwn.x));
            base = mix(vec3(0.010, 0.026, 0.014), vec3(0.046, 0.086, 0.032), clamp(0.55 * old + 0.75 * abs(v) + 0.7 * (fine - 0.45), 0.0, 1.0));
            // Rime on the tips, and what is left of the last fall.
            frost = 0.26 * smoothstep(0.48, 0.82, grain(vHere * 3.3).g + 0.26 * abs(v) + 0.22 * n.z - 0.12 + vOwn.y * 0.22);
            base = mix(base, vec3(0.115, 0.055, 0.026), smoothstep(0.10, 0.04, abs(v)) * float(kind == NEEDLE));
            through = 0.35;
        } else if (kind == PINE) {
            // Plates of bark with deep furrows, gray below and red above.
            float up = smoothstep(2.0, 9.0, along);
            vec2 q = vec2(v * mix(11.0, 8.0, up) + 0.4 * sin(along * 1.7 + vOwn.x), along * mix(1.5, 2.6, up) + vOwn.x * 3.0);
            float seam = cells(q + 0.7 * (grain(vec3(v * 3.0, along * 0.35, 0.2)).ga - 0.45)), flakes_ = grain(vec3(v * 5.0, along * 0.9, vOwn.x)).g;
            high = 0.026 * smoothstep(0.0, 0.40, seam) + 0.012 * flakes_;
            vec3 plate = mix(mix(vec3(0.052, 0.036, 0.028), vec3(0.235, 0.160, 0.120), flakes_), mix(vec3(0.120, 0.045, 0.020), vec3(0.420, 0.190, 0.080), flakes_), up);
            base = mix(vec3(0.020, 0.013, 0.010), plate, smoothstep(0.02, 0.32, seam));
        } else if (kind == BIRCH) {
            // White paper with dark lines across, burst open at its foot.
            float line = grain(vec3(v * 1.3, along * 5.5, vOwn.x)).g, scar = grain(vec3(v * 2.0 + 0.3, along * 0.85, vOwn.x + 0.5)).a;
            base = mix(vec3(0.42, 0.39, 0.36), vec3(0.70, 0.67, 0.62), fine);
            base = mix(base, vec3(0.50, 0.30, 0.19), 0.35 * smoothstep(0.50, 0.70, grain(vec3(v * 2.0, along * 0.4, 0.1)).b));
            base = mix(base, vec3(0.040, 0.032, 0.028), smoothstep(0.52, 0.62, line) * 0.86);
            float seam = cells(vec2(v * 9.0, along * 3.4 + vOwn.x) + 0.7 * (grain(vec3(v * 3.0, along * 0.7, 0.2)).ga - 0.45));
            scar = smoothstep(0.60, 0.70, scar + 0.34 * exp(-max(along, 0.0) * 2.6) + 0.10 * (fine - 0.5));
            base = mix(base, mix(vec3(0.022, 0.018, 0.016), vec3(0.150, 0.132, 0.116), smoothstep(0.04, 0.45, seam) * (0.4 + fine)), scar);
            high = mix(0.006 * line, 0.012 * smoothstep(0.0, 0.40, seam), scar);
        } else if (kind == TWIG) {
            base = mix(vec3(0.042, 0.028, 0.021), vec3(0.150, 0.104, 0.076), which);
            frost = 0.75 * smoothstep(-0.15, 0.55, n.z + 0.7 * (fine - 0.45));
        } else if (kind == STONE) {
            float coarse = grain(vHere * 1.3 + vOwn.x).g;
            base = mix(vec3(0.036, 0.038, 0.042), vec3(0.200, 0.198, 0.192), 0.5 * coarse + 0.5 * grain(vHere * 6.0).g);
            base = mix(base, vec3(0.230, 0.235, 0.150), 0.6 * smoothstep(0.58, 0.66, grain(vHere * 2.1 + 0.4).a));
            high = 0.030 * coarse;
            // Splashed as high as the creek reaches.
            wet = smoothstep(0.13, 0.02, vAt.z + 0.06 * (coarse - 0.5));
            base *= mix(1.0, 0.45, wet);
            // The gravel lies where no snow stays.
            wet = max(wet, step(0.5, v));
        } else if (kind == STRAW) {
            base = mix(vec3(0.230, 0.150, 0.068), vec3(0.460, 0.335, 0.165), which) * (0.55 + 0.6 * along);
            through = 0.55;
        } else if (kind == LEAF) {
            float vein = smoothstep(0.30, 0.48, abs(fract(along * 7.0 - 1.6 * abs(v)) - 0.5));
            base = mix(vec3(0.150, 0.058, 0.020), vec3(0.400, 0.190, 0.066), which) * (1.0 - 0.35 * vein) * (0.75 + 0.5 * fine);
            through = 0.85;
        } else if (kind == BERRY) {
            base = mix(vec3(0.200, 0.008, 0.006), vec3(0.460, 0.020, 0.012), 0.3 + 0.7 * which);
        } else {
            // A spruce has thin scales and lichen.
            float scale_ = cells(vec2(atan(n.y, n.x) * 5.0, vHere.z * 13.0 + 4.0 * fine)), some = grain(vHere * 3.1).g;
            base = mix(vec3(0.030, 0.021, 0.017), mix(vec3(0.070, 0.054, 0.044), vec3(0.150, 0.118, 0.096), some), smoothstep(0.02, 0.35, scale_));
            base = mix(base, vec3(0.200, 0.235, 0.185), 0.55 * smoothstep(0.56, 0.66, grain(vHere * 1.4 + 0.2).a));
            high = 0.010 * scale_;
            if (which == 0.0) base = vec3(0.012, 0.024, 0.017);
            if (along < -0.5) {
                float ring = grain(vec3(v * 1.7, 0.2, 0.4)).g;
                base = mix(vec3(0.150, 0.085, 0.045), vec3(0.420, 0.280, 0.150), 0.5 + 0.5 * sin(v * 70.0 + 9.0 * ring)) * (0.55 + 0.45 * v);
                high = 0.0;
            }
        }
        vec3 whole = n;
        if (high > 0.0) {
            n = normalize(mix(n, bump(n, high), near));
            n = bent(n, vHere * 5.0, 0.35 * near);
        }
        if (kind >= SPRUCE && kind <= STONE && kind != TWIG) {
            // The last storm came from the left, and what it blew against the
            // bark has kept in its furrows.
            float blown = dot(normalize(vFaces), normalize(vec3(-0.93, -0.20, 0.28))) + 1.25 * (grain(vHere * vec3(2.4, 2.4, 0.8)).g - 0.52) + 0.22 * (grain(vHere * 5.3).g - 0.5) - 7.0 * high;
            frost = max(frost, smoothstep(0.62, 1.02, blown) * 0.90);
            frost = max(frost, smoothstep(0.35, 0.70, whole.z + 0.5 * (fine - 0.5))) * (1.0 - wet);
            // What packed on to the foot of a bole: all white there, then in
            // patches, and farther up on the side it came from.
            if (kind != STONE && vHere.z < 1.0 && (kind != SPRUCE || which > 0.95)) {
                float up = max(vHere.z - 0.05, 0.0), top = 0.05 + 0.15 * max(dot(normalize(vFaces), normalize(vec3(-0.93, -0.20, 0.0))), 0.0);
                frost = max(frost, smoothstep(0.49, 0.56, 0.46 * grain(vHere * vec3(3.3, 3.3, 2.7)).g + 0.32 * grain(vHere * 10.0).a + 0.22 * grain(vHere * 29.0).g + 0.40 * exp(-up / top) - 0.15 - 0.20 * smoothstep(1.0, 3.5, up / top)));
            }
        }
        faces_ = dot(n, SUN);
        light = base * (SUNLIGHT * uBright * sun * (max(faces_, 0.0) + through * vec3(1.55, 1.35, 0.75) * max(-faces_, 0.10)) + around(n) * open);
        light = mix(light, snowy(bent(n, vHere * 3.0, 0.3), dir, open, sun, sun * 0.4), frost);
    }
    oColor = vec4(filmed(airy(light, off)), 1.0);
}
