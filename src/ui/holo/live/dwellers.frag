
// The coats of the squid, the octopus, the eels, the sea
// horses and the crabs.

float spots(vec2 q, out vec2 cell) {
    float near = 9.0;
    vec2 at = floor(q);
    cell = at;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 g = at + vec2(i, j);
        float d = length(g + 0.5 + 0.55 * (hash2(g) - 0.5) - q);
        if (d < near) { near = d; cell = g; }
    }
    return near;
}

// How the skin leans where it is uneven, from how high it is at a point.
vec3 leans(float high, vec3 n) {
    vec3 px = dFdx(vAt), py = dFdy(vAt), a = cross(py, n), b = cross(n, px);
    float whole = dot(px, a);
    return -(a * dFdx(high) + b * dFdy(high)) * sign(whole) / max(abs(whole), 1e-9);
}

void squid_coat(vec3 dir, inout vec3 n, out vec3 base, inout float gloss, inout float through) {
    float part = vTint.x, up = part == FIN ? 0.5 : vTint.w, toward = max(-dot(n, dir), 0.0);
    if (part == EYE) {
        float r = length(vTint.yz);
        vec3 ring = mix(vec3(0.72, 0.82, 0.84), vec3(0.30, 0.62, 0.66), smoothstep(0.75, 0.95, r));
        base = mix(ring, vec3(0.002), smoothstep(0.60, 0.54, length(vTint.yz * vec2(1.15, 1.0))));
        gloss = 1.0;
        return;
    }
    // As clear as frosted glass, with small spots of color on it that open
    // and close: waves of brown and gold run down its back.
    base = mix(vec3(0.80, 0.40, 0.33), vec3(0.88, 0.80, 0.80), smoothstep(0.55, -0.55, up));
    vec2 cell, q = part == LIMB ? vec2(vOn.x * 60.0, vTint.z * 3.0 + vOn.y * 60.0) : vec2(vOn.x * 58.0, (part == FIN ? vOn.y : atan(vOn.y, vOn.z + 0.02) * 0.09) * 58.0);
    float d = spots(q, cell), fine = smoothstep(1.1, 0.4, fwidth(q.x) + fwidth(q.y));
    float mood = 0.5 + 0.5 * sin(9.0 * vOn.x + 1.3 * uSecs + 20.0 * vOwn), back = smoothstep(-0.5, 0.7, up);
    float wide = (0.13 + 0.34 * mood * (0.4 + 0.6 * hash(cell))) * (0.30 + 0.70 * back);
    vec3 dye = mix(vec3(0.62, 0.075, 0.060), vec3(0.78, 0.34, 0.05), hash(cell + 7.0));
    float cover = mix(1.6 * wide, smoothstep(wide + 0.10, wide - 0.02, d), fine);
    base = mix(base, dye, clamp(cover, 0.0, 0.9) * (part == FIN ? 0.45 : 0.85));
    // It shimmers green and rose, by where one looks from.
    vec3 film = 0.5 + 0.5 * cos(TAU * (vec3(0.0, 0.33, 0.62) + 1.3 * toward + 1.5 * vOn.x + 0.4 * vOwn));
    base = mix(base, film * vec3(0.55, 0.95, 0.90) + 0.12, 0.34 * (part == FIN ? 0.5 : 1.0) * smoothstep(0.1, 0.9, block(vOn * 2.4 + vOwn).g + 0.25));
    if (part == FIN) base = mix(base, vec3(0.45, 0.85, 0.95), 0.6 * smoothstep(0.86, 0.97, vTint.z));
#ifdef MADE
    // So near a light it would bleach.
    base = pow(base, vec3(1.0, 1.35, 1.30)) * 0.62;
#endif
    gloss = 0.32;
    through = part == FIN ? 0.75 : 0.55;
}

void octopus_coat(vec3 dir, inout vec3 n, out vec3 base, inout float gloss, inout float through) {
    float part = vTint.x, mood = fract(vOwn), which = floor(vOwn);
    if (part == EYE) {
        // The slit in it lies level however the animal does.
        vec3 axis = normalize(vOn), level = normalize(cross(vec3(0.0, 0.0, 1.0), axis) + 1e-5), up = cross(axis, level);
        vec2 q = vec2(dot(n, level), dot(n, up));
        float r = length(q);
        base = mix(vec3(0.95, 0.66, 0.20), vec3(0.50, 0.22, 0.05), smoothstep(0.30, 0.78, r + 0.2 * block(vec3(q * 1.5, 0.3)).g));
        base = mix(base, vec3(0.002), smoothstep(0.20, 0.14, abs(q.y) + 0.10 * q.x * q.x) * smoothstep(0.66, 0.58, abs(q.x)));
        base = mix(base, vec3(0.16, 0.05, 0.03), smoothstep(0.74, 0.82, r));
        gloss = 0.9 * smoothstep(0.84, 0.76, r);
        return;
    }
    vec3 dark = which < 0.5 ? vec3(0.230, 0.022, 0.014) : vec3(0.150, 0.060, 0.022);
    vec3 warm = which < 0.5 ? vec3(0.820, 0.150, 0.050) : vec3(0.760, 0.360, 0.080);
    vec3 pale = which < 0.5 ? vec3(0.980, 0.560, 0.360) : vec3(0.950, 0.740, 0.420);
    vec4 large = block(vOn * 1.15 + 0.37 * which), small = block(vOn * 4.3), tiny = block(vOn * 11.0);
    // Clouds of color that come and go, and the net of dark lines in them.
    float tide = mix(large.g, large.b, 0.5 + 0.5 * sin(0.23 * uSecs)) + 0.16 * (small.g - 0.5);
    base = mix(pale, warm, smoothstep(0.66, 0.46, tide - 0.40 * (mood - 0.30)));
    base = mix(base, dark, smoothstep(0.42, 0.95, mood) * 0.55 * smoothstep(0.70, 0.35, tide));
    float vein = abs(small.g - 0.5) + 0.35 * abs(small.b - 0.5);
    base = mix(base, dark, (0.30 + 0.45 * mood) * smoothstep(0.075, 0.010, vein));
    base = mix(base, vec3(1.00, 0.86, 0.70), 0.45 * smoothstep(0.66, 0.74, small.r) * smoothstep(0.9, 0.4, mood));
    float warts = 0.0;
    if (part == ARM) {
        float s = vTint.z, a = (vTint.w - 0.5) * TAU, below = smoothstep(1.45, 1.05, abs(a));
        base = mix(base, mix(vec3(0.88, 0.70, 0.62), base, 0.25), below);
        // Two rows of suckers that grow smaller with it.
        float n_ = -17.0 * log(max(1.0 - s, 0.004)) + (a > 0.0 ? 0.5 : 0.0), seen = smoothstep(0.75, 0.25, fwidth(n_));
        vec2 q = vec2(fract(n_) - 0.5, (abs(a) - 0.50) / 0.90);
        float r = length(q);
        vec3 cup = mix(vec3(0.42, 0.17, 0.13), vec3(1.0, 0.88, 0.80), smoothstep(0.15, 0.27, r));
        base = mix(base, cup, seen * below * smoothstep(0.45, 0.40, r));
        base *= 1.0 - 0.45 * seen * below * smoothstep(0.09, 0.0, abs(r - 0.46));
        warts = 0.0016 * seen * below * smoothstep(0.46, 0.34, r) * smoothstep(0.12, 0.28, r);
        warts += (1.0 - below) * 0.0030 * smoothstep(0.52, 0.72, tiny.g);
    } else {
        warts = 0.0055 * smoothstep(0.50, 0.74, small.b) + 0.0030 * smoothstep(0.52, 0.72, tiny.g);
        if (part == WEB) {
            through = 0.55;
            base = mix(base, warm, 0.35);
        }
    }
    float close_ = smoothstep(0.030, 0.006, length(fwidth(vOn)));
    n = normalize(n + 0.75 * close_ * clamp(leans(warts, n), -1.2, 1.2));
    base *= 0.80 + 0.40 * tiny.g;
    gloss = 0.16;
}

void horse_coat(vec3 n, out vec3 base, inout float gloss, inout float through) {
    float part = vTint.x, t = vTint.y, which = floor(vOwn * 4.0);
    vec3 bright = which < 1.0 ? vec3(0.950, 0.480, 0.012) : which < 2.0 ? vec3(0.800, 0.110, 0.020) : which < 3.0 ? vec3(0.880, 0.230, 0.250) : vec3(0.960, 0.250, 0.010);
    vec3 dark = which < 1.0 ? vec3(0.300, 0.090, 0.006) : which < 2.0 ? vec3(0.170, 0.015, 0.010) : which < 3.0 ? vec3(0.300, 0.040, 0.070) : vec3(0.260, 0.040, 0.008);
    if (part == EYE) {
        float r = vTint.w;
        base = mix(vec3(0.95, 0.72, 0.22), vec3(0.002), smoothstep(0.62, 0.54, r));
        base = mix(base, dark * 0.5, smoothstep(0.86, 0.94, r));
        gloss = 1.0;
        return;
    }
    if (part == FIN) {
        // Clear, with rays in it and a dark edge.
        float ray = smoothstep(0.30, 0.05, abs(fract(t * (vTint.z == 0.0 ? 15.0 : 8.0)) - 0.5));
        base = mix(mix(bright, vec3(0.95, 0.90, 0.75), 0.55), dark, 0.45 * ray + 0.35 * smoothstep(0.80, 0.95, vTint.w));
        gloss = 0.15;
        through = 0.70;
        return;
    }
    // The rings too run together where they are too fine to be seen.
    float ring = mix(vTint.z, 0.55, smoothstep(0.25, 0.60, fwidth(t * 46.0)));
    float cloud = block(vOn * 1.9 + 0.31 * which).g, small = block(vOn * 9.0).g, belly = smoothstep(-0.1, 0.9, vTint.w);
    base = mix(bright, dark, smoothstep(0.50, 0.72, cloud) * 0.60);
    if (part == BODY) {
        // The furrows between its rings are dark, and the knobs pale.
        base = mix(base * 0.55, base, smoothstep(0.05, 0.55, ring));
        base = mix(base, mix(bright, vec3(1.0, 0.93, 0.78), 0.45), 0.25 * smoothstep(0.75, 1.0, ring));
        base = mix(base, mix(bright, vec3(1.0, 0.92, 0.74), 0.45), 0.40 * belly * smoothstep(0.42, 0.30, t));
        // Its tail is banded.
        base = mix(base, dark, 0.45 * smoothstep(0.45, 0.55, t) * smoothstep(0.35, 0.65, sin(t * 62.0)));
    } else {
        // Stripes run out from the eye, and across the snout.
        base = mix(base, dark, 0.55 * smoothstep(0.50, 0.58, t) * smoothstep(0.2, 0.8, sin(t * 58.0)));
        base = mix(base, mix(bright, vec3(1.0, 0.92, 0.74), 0.5), 0.35 * smoothstep(0.3, -0.7, vTint.w));
    }
    vec2 cell;
    float d = spots(vec2(vOn.y * 60.0 + vOn.x * 22.0, vOn.z * 60.0), cell);
    base = mix(base, vec3(1.0, 0.95, 0.85), 0.50 * smoothstep(0.24, 0.14, d) * step(0.62, hash(cell)));
    base *= 0.82 + 0.36 * small;
    gloss = 0.14;
    through = 0.18;
}

void eel_coat(vec3 dir, inout vec3 n, out vec3 base, inout float gloss, inout float through) {
    float part = vTint.x, t = vTint.y, up = part == FIN ? 1.0 : vTint.w;
    if (part == EYE) {
        base = mix(vec3(0.90, 0.86, 0.70), vec3(0.003, 0.004, 0.012), smoothstep(0.66, 0.58, up));
        gloss = 1.0;
        return;
    }
    // Where round the body it is, rolled out.
    vec2 q = vec2(t, part == FIN ? 0.25 + 0.03 * vTint.w : asin(clamp(vTint.w, -1.0, 1.0)) / TAU);
    vec2 cell;
    float grain = block(vec3(q * vec2(5.0, 1.2), 0.3 + vOwn)).g, tiny = block(vec3(q * vec2(24.0, 5.0), 0.7)).g;
    if (vOwn < 0.5) {
        // The green one: yellow slime over blue skin.
        base = mix(vec3(0.170, 0.260, 0.030), vec3(0.720, 0.700, 0.080), smoothstep(0.32, 0.68, grain));
        base = mix(base, vec3(0.55, 0.60, 0.16), 0.35 * smoothstep(0.2, -0.9, up));
    } else {
        // The honeycomb one: dark cells, and pale lines between.
        vec2 p = q * vec2(29.0, 4.6);
        // Where a line is finer than a point of the picture it would sparkle
        // as the eel moves: there they run together.
        float fine = min(length(vec2(fwidth(p.x), fwidth(p.y))), 2.0);
        float one = 9.0, two = 9.0;
        for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
            vec2 g = floor(p) + vec2(i, j);
            float d = length(g + 0.5 + 0.60 * (hash2(g) - 0.5) - p);
            if (d < one) { two = one; one = d; } else two = min(two, d);
        }
        base = mix(vec3(0.92, 0.82, 0.55), vec3(0.085, 0.045, 0.022), mix(smoothstep(0.09 - 0.35 * fine, 0.21 + 0.60 * fine, two - one), 0.58, smoothstep(0.20, 0.80, fine)));
    }
    base *= 0.70 + 0.60 * mix(grain, tiny, 0.5);
    if (part == FIN) {
        through = 0.45;
        base = mix(base, vOwn < 0.5 ? vec3(0.50, 0.62, 0.10) : vec3(0.92, 0.84, 0.62), 0.8 * smoothstep(0.72, 0.92, vTint.w));
    }
    // Within its mouth, the hole of its gill, and its nose.
    float in_ = part == LIMB ? smoothstep(0.45, 0.70, up) : part == BODY ? smoothstep(-0.55, -0.75, up) * smoothstep(0.094, 0.082, t) : 0.0;
    base = mix(base, mix(vec3(0.75, 0.32, 0.26), vec3(0.10, 0.015, 0.015), smoothstep(0.02, 0.09, t)), in_);
    if (part == BODY) {
        base *= 1.0 - 0.85 * smoothstep(0.0085, 0.0060, length(vec2(t - 0.172, q.y * 0.25)));
        float wrinkles = sin(t * 520.0) * smoothstep(0.105, 0.13, t) * smoothstep(0.24, 0.18, t);
        base *= 1.0 - 0.10 * wrinkles * smoothstep(1.5, 0.5, fwidth(t * 520.0));
    }
    gloss = 0.24 * (1.0 - in_);
}

void crab_coat(vec3 dir, inout vec3 n, out vec3 base, inout float gloss, inout float through) {
    float part = vTint.x;
    if (part == EYE) {
        base = vec3(0.006, 0.005, 0.008);
        gloss = 1.0;
        return;
    }
    vec3 red = vOwn < 0.55 ? vec3(1.00, 0.150, 0.030) : vec3(0.98, 0.36, 0.050), dark = vOwn < 0.55 ? vec3(0.42, 0.026, 0.016) : vec3(0.40, 0.090, 0.018);
    float grain = block(vOn * 4.0 + vOwn).g, tiny = block(vOn * 17.0).g, warts = 0.0;
    base = mix(red, dark, smoothstep(0.42, 0.72, grain));
    float below = smoothstep(0.15, -0.35, vFaces.z);
    if (part == BODY) {
        // The H on its back, and small pale warts.
        vec2 q = vTint.yz;
        float groove = smoothstep(0.050, 0.010, abs(abs(q.y) - 0.30 - 0.14 * q.x * q.x)) * smoothstep(0.62, 0.40, abs(q.x)) + smoothstep(0.045, 0.010, abs(q.x + 0.10)) * smoothstep(0.32, 0.26, abs(q.y));
        base *= 1.0 - 0.55 * clamp(groove, 0.0, 1.0);
        base = mix(base, vec3(0.93, 0.62, 0.34), 0.55 * smoothstep(0.60, 0.72, tiny));
        base = mix(base, vec3(0.92, 0.66, 0.40), 0.45 * smoothstep(0.88, 1.0, length(q)));
        warts = 0.0045 * smoothstep(0.50, 0.75, tiny) - 0.0040 * groove;
    } else if (part == LIMB) {
        // Bands, and a dark claw at the end of each leg.
        base = mix(base, vec3(1.00, 0.60, 0.30), 0.45 * smoothstep(0.25, 0.75, sin(vTint.y * 26.0)));
        base = mix(base, vec3(0.045, 0.020, 0.015), smoothstep(0.90, 0.95, vTint.y));
        warts = 0.0025 * tiny;
    } else {
        float finger = step(0.5, vTint.z);
        base = mix(base, vec3(0.94, 0.70, 0.46), 0.50 * smoothstep(0.55, 0.72, tiny));
        base = mix(base, vec3(0.040, 0.016, 0.014), finger * smoothstep(0.40, 0.62, vTint.y));
        warts = 0.0040 * smoothstep(0.50, 0.75, tiny);
    }
    base = mix(base, vec3(0.95, 0.62, 0.38), 0.45 * below);
    n = normalize(n + 0.7 * smoothstep(0.030, 0.006, length(fwidth(vOn))) * clamp(leans(warts, n), -1.2, 1.2));
    gloss = 0.22;
}

void dweller(vec3 dir, inout vec3 n, out vec3 base, inout float gloss, inout float through) {
    if (uKind == SQUID) squid_coat(dir, n, base, gloss, through);
    else if (uKind == OCTOPUS) octopus_coat(dir, n, base, gloss, through);
    else if (uKind == CRAB) crab_coat(dir, n, base, gloss, through);
    else if (uKind == SEAHORSE) horse_coat(n, base, gloss, through);
    else eel_coat(dir, n, base, gloss, through);
}
