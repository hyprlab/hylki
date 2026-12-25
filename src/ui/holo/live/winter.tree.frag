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
    vec2 sunny = sun_at(vAt, 0.022);
    float fine = grain(vHere * 2.7).g, sun = sunny.x, through = 0.0;
    vec3 light, base;
    if (kind == SNOW) {
        if (dot(n, dir) > 0.15) n = -n;
        n = bent(n, vHere * 1.45, 0.55);
        n = bent(n, vHere * 6.1, 0.28 * near);
        light = snowy(n, dir, open, sun, sunny.y) + crystals(vAt, dir, far, sun) * max(n.z, 0.0);
    } else {
        float faces_ = 0.0, frost = 0.0, high = 0.0;
        if (kind == NEEDLE || kind == SPRAY) {
            float old = hash(vec2(which * 91.0, vOwn.x));
            base = mix(vec3(0.012, 0.036, 0.020), vec3(0.050, 0.108, 0.036), clamp(0.55 * old + 0.75 * abs(v) + 0.7 * (fine - 0.45), 0.0, 1.0));
            // Rime on the tips, and what is left of the last fall.
            frost = 0.55 * smoothstep(0.42, 0.72, grain(vHere * 3.3).g + 0.26 * abs(v) + 0.22 * n.z - 0.12 + vOwn.y * 0.22);
            base = mix(base, vec3(0.115, 0.055, 0.026), smoothstep(0.10, 0.04, abs(v)) * float(kind == NEEDLE));
            through = 0.35;
        } else if (kind == PINE) {
            // Plates of bark with deep furrows, gray below and red above.
            float up = smoothstep(2.0, 9.0, along);
            vec2 q = vec2(v * mix(11.0, 8.0, up) + 0.4 * sin(along * 1.7 + vOwn.x), along * mix(1.5, 2.6, up) + vOwn.x * 3.0);
            float seam = cells(q + 0.7 * (grain(vec3(v * 3.0, along * 0.35, 0.2)).ga - 0.45)), flakes_ = grain(vec3(v * 5.0, along * 0.9, vOwn.x)).g;
            high = 0.026 * smoothstep(0.0, 0.40, seam) + 0.012 * flakes_;
            vec3 plate = mix(mix(vec3(0.105, 0.078, 0.064), vec3(0.260, 0.200, 0.165), flakes_), mix(vec3(0.200, 0.085, 0.036), vec3(0.420, 0.200, 0.085), flakes_), up);
            base = mix(vec3(0.020, 0.013, 0.010), plate, smoothstep(0.02, 0.32, seam));
        } else if (kind == BIRCH) {
            // White paper with dark lines across, black and torn at its foot.
            float line = grain(vec3(v * 1.3, along * 5.5, vOwn.x)).g, scar = grain(vec3(v * 2.0 + 0.3, along * 0.85, vOwn.x + 0.5)).a;
            base = mix(vec3(0.60, 0.555, 0.50), vec3(0.80, 0.77, 0.72), fine);
            base = mix(base, vec3(0.50, 0.30, 0.19), 0.35 * smoothstep(0.50, 0.70, grain(vec3(v * 2.0, along * 0.4, 0.1)).b));
            base = mix(base, vec3(0.040, 0.032, 0.028), smoothstep(0.60, 0.68, line) * 0.80);
            base = mix(base, vec3(0.022, 0.018, 0.016), smoothstep(0.68, 0.74, scar + 0.30 * exp(-max(along, 0.0) * 2.4)));
            high = 0.006 * line;
        } else if (kind == TWIG) {
            base = mix(vec3(0.062, 0.034, 0.024), vec3(0.150, 0.092, 0.062), which);
            frost = 0.75 * smoothstep(-0.15, 0.55, n.z + 0.7 * (fine - 0.45));
        } else if (kind == STONE) {
            float coarse = grain(vHere * 1.3 + vOwn.x).g;
            base = mix(vec3(0.050, 0.052, 0.058), vec3(0.215, 0.210, 0.205), 0.5 * coarse + 0.5 * grain(vHere * 6.0).g);
            base = mix(base, vec3(0.230, 0.235, 0.150), 0.6 * smoothstep(0.58, 0.66, grain(vHere * 2.1 + 0.4).a));
            high = 0.030 * coarse;
        } else if (kind == STRAW) {
            base = mix(vec3(0.330, 0.210, 0.090), vec3(0.560, 0.410, 0.200), which) * (0.55 + 0.6 * along);
            through = 0.55;
        } else if (kind == LEAF) {
            float vein = smoothstep(0.30, 0.48, abs(fract(along * 7.0 - 1.6 * abs(v)) - 0.5));
            base = mix(vec3(0.220, 0.082, 0.026), vec3(0.480, 0.225, 0.075), which) * (1.0 - 0.35 * vein) * (0.75 + 0.5 * fine);
            through = 0.85;
        } else {
            // A spruce has thin scales and lichen.
            float scale_ = cells(vec2(atan(n.y, n.x) * 5.0, vHere.z * 13.0 + 4.0 * fine)), some = grain(vHere * 3.1).g;
            base = mix(vec3(0.030, 0.021, 0.017), mix(vec3(0.120, 0.088, 0.070), vec3(0.200, 0.160, 0.135), some), smoothstep(0.02, 0.35, scale_));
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
            frost = max(frost, smoothstep(0.35, 0.70, whole.z + 0.5 * (fine - 0.5)));
        }
        faces_ = dot(n, SUN);
        light = base * (SUNLIGHT * uBright * sun * (max(faces_, 0.0) + through * vec3(1.0, 0.85, 0.45) * max(-faces_, 0.15)) + SKYLIGHT * open * (0.60 + 0.40 * n.z) + vec3(0.045, 0.070, 0.135) * (0.35 + 0.65 * open) * max(-n.z, 0.0));
        light = mix(light, snowy(bent(n, vHere * 3.0, 0.3), dir, open, sun, sun * 0.4), frost);
    }
    oColor = vec4(shown(airy(light, off)), 1.0);
}
