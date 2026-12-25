// Leaves, stalks, bark and stones, all of it wet.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vOwn;            // its plant's number, and how far out and up it is on that
uniform float uDown;

// Dark and pale of each kind of leaf.
const vec3 DARK[20] = vec3[20](
    vec3(0.0), vec3(0.0), vec3(0.0), vec3(0.0),
    vec3(0.016, 0.070, 0.018), vec3(0.026, 0.092, 0.016), vec3(0.008, 0.050, 0.016), vec3(0.020, 0.080, 0.010),
    vec3(0.012, 0.052, 0.012), vec3(0.018, 0.078, 0.014), vec3(0.016, 0.080, 0.016), vec3(0.010, 0.052, 0.020),
    vec3(0.022, 0.085, 0.020), vec3(0.018, 0.075, 0.012), vec3(0.040, 0.130, 0.014), vec3(0.034, 0.090, 0.012),
    vec3(0.024, 0.095, 0.014), vec3(0.028, 0.080, 0.018), vec3(0.200, 0.008, 0.008), vec3(0.50, 0.40, 0.46));
const vec3 PALE[20] = vec3[20](
    vec3(0.0), vec3(0.0), vec3(0.0), vec3(0.0),
    vec3(0.070, 0.190, 0.034), vec3(0.110, 0.240, 0.036), vec3(0.030, 0.125, 0.026), vec3(0.105, 0.230, 0.024),
    vec3(0.055, 0.150, 0.026), vec3(0.090, 0.200, 0.030), vec3(0.085, 0.215, 0.030), vec3(0.035, 0.125, 0.036),
    vec3(0.080, 0.200, 0.036), vec3(0.075, 0.195, 0.026), vec3(0.165, 0.310, 0.036), vec3(0.150, 0.230, 0.036),
    vec3(0.100, 0.240, 0.030), vec3(0.110, 0.200, 0.036), vec3(0.400, 0.030, 0.014), vec3(0.74, 0.68, 0.70));

// The skin leans as it would with its points `high` meters further out.
vec3 bump(vec3 n, float high) {
    vec3 px = dFdx(vAt), py = dFdy(vAt), a = cross(py, n), b = cross(n, px);
    float all = dot(px, a);
    vec3 lean = sign(all) * (dFdx(high) * a + dFdy(high) * b);
    return normalize(abs(all) * n - clamp(lean, -abs(all) * 1.6, abs(all) * 1.6));
}

// The same for what is as fine as grain, where a difference between points
// of the picture would only sparkle.
vec3 grainy(vec3 n, vec3 p, float much) {
    return normalize(n + much * (block(p).gar + 0.5 * block(p * 2.7 + 0.3).rga - vec3(0.67)));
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

void main() {
    if (uDown < 0.0 && vAt.z < 0.0) discard;
    int kind = int(vTint.x + 0.5);
    float v = vTint.y, t = vTint.w, side_ = abs(v), which = vTint.z;
    float own = fract(which * 7.3 + vOwn.x * 0.37), other = fract(which * 23.7 + vOwn.x * 1.71);
    vec3 off = vAt - uEye;
    float far = length(off), near = smoothstep(11.0, 3.0, far);
    vec3 dir = off / far, n = normalize(vFaces);
    bool leaf = kind >= EAR;
    if (kind == SLIT) {
        // Slits from the edge toward the rib, and holes between them.
        float s = (t - 0.32 * side_) * 7.0 + 0.5 * own + 0.12 * sin(t * 19.0 + own * 9.0), cell = fract(s) - 0.5;
        float one = hash(vec2(floor(s), which * 31.0 + sign(v)));
        float deep = smoothstep(0.26 + 0.24 * one, 0.70, side_);
        if (abs(cell) < 0.20 * sqrt(deep) && t > 0.05 && t < 0.92) discard;
        vec2 hole = vec2((fract(s + 0.5) - 0.5) * 1.15, (side_ - 0.21 - 0.05 * one) * 2.9);
        if (length(hole) < 0.10 + 0.09 * one && t > 0.16 && t < 0.80) discard;
    } else if (kind == FERN) {
        // Each leaflet is cut to its rib into lobes of its own.
        float tooth = abs(fract(t * 11.0 - 0.35 * side_ * sign(v)) - 0.5) * 2.0;
        if (side_ > 0.30 + 0.80 * sqrt(1.0 - tooth * tooth) && t < 0.96) discard;
    }
    // Something has eaten of some of the broad ones.
    if (leaf && (kind <= SLIT || kind == STRIPED || kind == GINGER) && other > 0.62 && far < 9.0) {
        vec2 q = vec2(v * 2.6, t * 6.0) + own * 40.0, cell = floor(q);
        vec2 h = hash2(cell + 1.7);
        float d = length((fract(q) - 0.3 - 0.4 * h) * vec2(1.0, 0.8)) + 0.05 * sin(atan(fract(q.y) - 0.5, fract(q.x) - 0.5) * 5.0);
        if (h.x > 0.80 && d < 0.05 + 0.16 * h.y) discard;
    }
    bool below = dot(vFaces, dir) > 0.0;
    if (below) n = -n;
    float open = open_at(vAt), sun = sun_at(vAt + vec3(0.0, 0.0, 0.03));
    float fine = block(vAt * 1.7).g;
    vec3 light;
    float gloss = 0.05, film = 0.0;
    if (leaf) {
        vec3 dark = DARK[kind], pale = PALE[kind];
        // Every plant has a green of its own, every leaf its age: the young
        // are light, a few of the old turn yellow.
        float hue = fract(vOwn.x * 0.619);
        vec3 base = mix(dark, pale, clamp(own * 0.70 + 0.55 * (fine - 0.42), 0.0, 1.0));
        base *= mix(vec3(0.82, 0.92, 1.25), vec3(1.30, 1.04, 0.72), hue);
        float old = smoothstep(0.93, 0.99, other) * float(kind != CLAW && kind != PETAL && kind != STRAP);
        base = mix(base, pale * vec3(1.30, 1.18, 0.85), smoothstep(0.12, 0.0, other) * 0.70);
        bool dead = kind == BANANA && which == 1.0;
        float vein = 0.0, high = 0.0, grain = block(vec3(v * 1.3 + own * 5.0, t * 3.1, which)).g;
        // A rib, and what leaves it on both sides with the skin arched up
        // between.
        float many = 0.0, lean = 0.0, tall = 0.0, rib = 0.030;
        if (kind == EAR) { many = 8.0; lean = 0.34; tall = 0.0060; }
        else if (kind == BANANA) { many = 58.0; lean = 0.05; tall = 0.0011; rib = 0.055; }
        else if (kind == SLIT) { many = 7.0; lean = 0.32; tall = 0.0045; }
        else if (kind == STRIPED) { many = 13.0; lean = 0.22; tall = 0.0022; }
        else if (kind == PAINTED) { many = 6.0; lean = 0.30; tall = 0.0014; }
        else if (kind == GINGER) { many = 26.0; lean = 0.30; tall = 0.0007; rib = 0.05; }
        else if (kind == SHRUB) { many = 9.0; lean = 0.26; tall = 0.0014; rib = 0.05; }
        else if (kind == NEST) { many = 40.0; lean = 0.12; tall = 0.0009; rib = 0.10; }
        else if (kind == CREEPER) { many = 4.0; lean = 0.30; tall = 0.0010; rib = 0.06; }
        if (many > 0.0) {
            // No two of them quite as far apart.
            float s = (t - lean * side_ * (1.0 - 0.25 * side_)) * many + 0.16 * sin(t * many * 1.7 + own * 20.0) + (v > 0.0 ? 0.0 : 0.37);
            float d = abs(fract(s) - 0.5), pixel = fwidth(s), seen = clamp(0.20 / max(pixel, 1e-3), 0.0, 1.0);
            vein = smoothstep(0.050 * (many > 20.0 ? 2.4 : 1.0) + pixel, 0.0, 0.5 - d) * seen * (1.0 - 0.45 * side_);
            float ribbed = smoothstep(rib * (1.0 - 0.7 * t) + fwidth(v), rib * 0.35, side_) * smoothstep(1.0, 0.85, t);
            high = tall * (1.0 - pow(2.0 * d, 2.6)) * seen * smoothstep(0.0, 0.14, side_);
            // The finest of them only mottle it.
            if (many < 20.0) base *= 1.0 + 0.55 * near * (block(vec3(s * 0.55, v * many * 0.16, which)).a - 0.45);
            vec3 line = kind == EAR ? pale * 1.35 + vec3(0.020, 0.030, 0.012) : kind == BANANA ? pale * 1.12 : kind == NEST || kind == PAINTED ? base * 0.55 : pale * 1.30 + 0.012;
            float strong = kind == BANANA || kind == GINGER ? 0.22 : kind == SLIT ? 0.30 : 0.55;
            if (kind == NEST) line = vec3(0.060, 0.034, 0.014);
            base = mix(base, kind == NEST ? base * 0.8 : line, vein * strong);
            base = mix(base, line * 1.15, ribbed * 0.85);
            vein = max(vein, ribbed);
        }
        if (kind == STRIPED) {
            // Pale feathers along the veins, and dark ones between.
            float s = (t - 0.26 * side_) * 13.0 + own;
            float feather_ = smoothstep(0.28, 0.40, abs(fract(s) - 0.5)) * smoothstep(0.92, 0.70, side_ + 0.22 * hash(vec2(floor(s), which))) * smoothstep(0.02, 0.10, side_);
            vec3 mark = hue > 0.55 ? vec3(0.52, 0.26, 0.28) : vec3(0.24, 0.40, 0.18);
            base = mix(base, mark, feather_ * 0.80);
            if (below) base = vec3(0.150, 0.022, 0.060);
        } else if (kind == PAINTED) {
            // A red or a white heart that runs out into the green.
            vec3 paint = hue < 0.45 ? vec3(0.38, 0.028, 0.055) : hue < 0.75 ? vec3(0.56, 0.24, 0.26) : vec3(0.48, 0.55, 0.42);
            float into = side_ * 0.75 + abs(t - 0.36) * 0.95 + 0.50 * (grain - 0.45);
            base = mix(paint, base, smoothstep(0.42, 0.62, into));
            base = mix(base, vec3(0.42, 0.016, 0.045), vein * 0.75);
        } else if (kind == STRAP) {
            vec3 heart = hue < 0.35 ? vec3(0.50, 0.020, 0.022) : hue < 0.65 ? vec3(0.56, 0.14, 0.016) : vec3(0.44, 0.030, 0.120);
            base = mix(base, heart, smoothstep(0.40, 0.72, which + 0.10 * t));
            base = mix(base, base * vec3(1.5, 1.4, 1.3) + 0.02, smoothstep(0.40, 0.5, abs(fract(v * 3.5) - 0.5)) * 0.35);
            many = 1.0;
        } else if (kind == CLAW) {
            base = mix(base, vec3(0.50, 0.25, 0.020), smoothstep(0.78, 1.0, max(side_, t)) * 0.8);
        } else if (kind == PETAL) {
            vec3 lip = vec3(0.62, 0.030, 0.30);
            base = mix(base, hue > 0.5 ? vec3(0.80, 0.30, 0.56) : base, 0.8);
            base = mix(lip, base, smoothstep(0.10, 0.34, t));
        } else if (kind == FAN) {
            high = 0.0;
            base *= 0.86 + 0.20 * smoothstep(-1.0, 1.0, v);
        }
        if (kind != CLAW && kind != PETAL && kind != STRAP) {
            // Yellow first, then brown from the edge in, and spots.
            float edge_ = max(smoothstep(0.80, 1.0, side_), smoothstep(0.90, 1.0, t)) + 0.9 * (grain - 0.5);
            float ill = old + 0.55 * smoothstep(0.55, 0.85, own);
            base = mix(base, vec3(0.215, 0.185, 0.030), clamp(old * (0.45 + 0.5 * side_ + 0.6 * (grain - 0.4)), 0.0, 0.80) * (1.0 - 0.5 * vein));
            base = mix(base, vec3(0.120, 0.062, 0.022), smoothstep(0.55, 0.95, edge_ * (0.55 + 0.6 * ill)) * 0.9);
            if (kind <= SLIT || kind == STRIPED || kind == GINGER) {
                // A few spots, brown within and pale around.
                vec2 q = vec2(v * 3.1 + own * 13.0, t * 9.0 + which * 7.0), cell = floor(q);
                vec2 h = hash2(cell + 4.1);
                float d = length(fract(q) - 0.25 - 0.5 * h) + 0.22 * (block(vec3(q * 0.9, own)).a - 0.45), size = 0.05 + 0.13 * h.y * h.y;
                float some = step(1.0 - 0.42 * ill, h.x) * near;
                base = mix(base, base * vec3(2.0, 1.6, 0.9), smoothstep(size * 2.0, size, d) * some * 0.6);
                base = mix(base, vec3(0.075, 0.040, 0.018), smoothstep(size, size * 0.6, d) * some * 0.85);
            }
        }
        if (dead) {
            base = mix(vec3(0.070, 0.040, 0.018), vec3(0.260, 0.165, 0.075), grain);
            high += 0.006 * grain;
        }
        // Water stands on it in beads, and some of it runs to the tip.
        vec2 q = vec2(v * 8.0, t * 17.0) + own * 40.0, cell = floor(q);
        vec2 h = hash2(cell), d = fract(q) - 0.25 - 0.5 * h;
        float broad = float(kind <= SLIT || kind == STRIPED || kind == PAINTED);
        float close_ = smoothstep(7.0, 2.5, far) * broad;
        float bead = smoothstep(0.15 * h.x + 0.04, 0.0, length(d)) * step(0.55, h.y) * close_;
        high += 0.0035 * bead;
        if (near > 0.0) n = bump(n, high * near * (below ? -0.8 : 1.0));
        float run = smoothstep(0.50, 0.92, block(vec3(v * 1.6 + own * 3.0, t * 0.35 - uSecs * 0.045, own)).a);
        // Wax in some places, dust and weed in others.
        film = (0.30 + 0.70 * run) * (0.55 + 0.75 * grain);
        // Down among the stalks little light is left.
        float deep = 0.38 + 0.62 * smoothstep(0.02, 0.62, vOwn.y * 0.8 + vOwn.z * 0.45);
        float lit = sun * open * deep;
        light = base * SKYLIGHT * (lit * (0.22 + 1.12 * max(dot(n, LIGHT), 0.0)) + 0.070 * open * deep + 0.012);
        if (below) {
            // From beneath it is dull and pale, but for the light that comes
            // through it.
            light = mix(light, vec3(dot(light, vec3(0.3, 0.6, 0.1))), 0.25) * 0.85;
            light += base * vec3(1.65, 1.40, 0.42) * lit * abs(dot(n, LIGHT)) * (dead || kind >= CLAW ? 0.30 : 1.0) * (1.0 - 0.55 * vein);
            film *= 0.35;
        }
        gloss = kind == FERN || kind == GRASS || kind == PAINTED ? 0.018 : kind == PETAL ? 0.012 : kind == EAR || kind == SLIT || kind == NEST ? 0.050 : 0.034;
        if (dead) film *= 0.3;
        light *= 1.0 + 0.4 * bead;
    } else {
        vec3 base;
        float high = 0.0, grain = 0.0;
        if (kind == BARK) {
            // Furrows along it, plates between them, and what grows on them.
            float along = t * 15.0;
            vec2 q = vec2(v * 9.0 + 0.35 * sin(along * 1.3 + vOwn.x), along * 1.1 + vOwn.x);
            float crack = cells(q + 0.5 * (block(vec3(v * 3.0, along * 0.3, 0.2)).ga - 0.45));
            float rough_ = block(vec3(v * 4.0, along * 0.55, vOwn.x)).g;
            high = 0.020 * smoothstep(0.0, 0.35, crack);
            base = mix(vec3(0.022, 0.017, 0.012), vec3(0.135, 0.108, 0.080), smoothstep(0.02, 0.45, crack) * (0.45 + 0.8 * rough_));
            float lichen = smoothstep(0.60, 0.68, block(vAt * 0.83 + 0.4 + vOwn.x).a);
            base = mix(base, vec3(0.240, 0.270, 0.210), lichen * 0.55);
            float moss = smoothstep(0.40, 0.66, block(vAt * 0.55 + vOwn.x).b + 0.30 * max(n.z, 0.0) + 0.16 * exp(-max(vAt.z, 0.0) * 0.5) + 0.35 * (rough_ - 0.45) - 0.04);
            float tufts = block(vAt * 5.5).g;
            base = mix(base, mix(vec3(0.016, 0.044, 0.007), vec3(0.120, 0.190, 0.026), tufts), moss * 0.92);
            high *= 1.0 - moss;
            grain = mix(0.55, 1.1, moss);
            gloss = 0.040 * (1.0 - moss * 0.8);
            // Within the fallen one it is dark and rotten.
            base = mix(vec3(0.012, 0.007, 0.004) * (0.5 + rough_), base, smoothstep(0.05, 0.50, which));
        } else if (kind == ROCK) {
            float tufts = block(vAt * 5.5).g, coarse = block(vAt * 2.4 + 0.3).g;
            float moss = smoothstep(0.42, 0.66, n.z + 0.7 * (fine - 0.5) + 0.3 * (tufts - 0.5)) * smoothstep(0.02, 0.16, vAt.z);
            base = mix(vec3(0.020, 0.022, 0.022), vec3(0.115, 0.115, 0.105), 0.35 * coarse + 0.65 * tufts);
            base = mix(base, vec3(0.200, 0.215, 0.180), smoothstep(0.63, 0.70, block(vAt * 1.9).a) * 0.5 * smoothstep(0.03, 0.14, vAt.z));
            base *= mix(0.45, 1.0, smoothstep(-0.05, 0.07, vAt.z));
            base = mix(base, mix(vec3(0.018, 0.048, 0.008), vec3(0.125, 0.200, 0.028), tufts), moss * 0.94);
            grain = mix(0.75 + 0.3 * coarse, 1.2, moss);
            gloss = 0.07 * (1.0 - 0.85 * moss);
        } else if (kind == FUNGUS) {
            base = mix(vec3(0.110, 0.055, 0.024), vec3(0.62, 0.50, 0.32), smoothstep(0.1, 0.95, t + 0.10 * sin(t * 34.0)));
            if (v > 0.5) base = vec3(0.50, 0.44, 0.32);
            high = 0.0015 * sin(t * 34.0);
            gloss = 0.02;
        } else {
            // Stalks: green ones, and by what they are numbered old and
            // woody.
            base = mix(vec3(0.034, 0.085, 0.018), vec3(0.120, 0.165, 0.036), own);
            base = mix(base, vec3(0.075, 0.052, 0.032) * (0.6 + 0.9 * fine), smoothstep(0.70, 0.74, which));
            // The stem of a banana is of old sheaths.
            if (v > 0.5) base = mix(vec3(0.050, 0.055, 0.020), vec3(0.170, 0.110, 0.048), block(vec3(vAt.xy * 1.5, vAt.z * 0.35)).g);
            grain = 0.35;
        }
        if (near > 0.0) n = bump(n, high * near);
        n = grainy(n, vAt * 1.9, grain * (0.35 + 0.65 * near));
        film = 0.7;
        light = base * SKYLIGHT * (sun * open * (0.34 + 0.74 * max(dot(n, LIGHT), 0.0)) + 0.13 * open + 0.03);
    }
    float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 5.0);
    vec3 way = reflect(dir, n);
    light += around(way, open) * (gloss + (leaf ? 0.30 : 0.42) * graze) * film * (0.25 + 0.75 * sun);
    // Where the water stands thickest it glistens.
    float glint = pow(max(dot(way, normalize(vec3(0.06, 0.40, 0.90))), 0.0), 260.0) + 0.7 * pow(max(dot(way, normalize(vec3(-0.35, 0.05, 0.93))), 0.0), 420.0);
    light += vec3(1.0, 1.15, 1.05) * glint * film * (0.20 + 1.10 * sun) * open * (leaf ? 0.75 : 0.35);
    oColor = vec4(shown(airy(light * 1.08, off)), 1.0);
}
