// What all of it is of: leaves with their veins, their age and the water on
// them, bark, moss, stone and soil. Reckoned once for each point of the
// picture, from what first.frag left there.
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uFolded;
uniform highp sampler2D uPlace;
uniform highp sampler2D uPlaces;
uniform float uSecs;
uniform float uRain;
ON(0) out vec4 oBase;    // the color, and how much light goes through it
ON(1) out vec4 oFaces;   // the way it faces, how wet it is, and how open it lies

// The sheets of skins.rs.
const float NET = 0.0, TUFTS = 1.0, SPLITS = 2.0, STONE = 3.0, DUFF = 4.0, BEADS = 5.0, GRAIN = 6.0;

vec3 vRest;              // where it is
vec4 vTint;
vec3 vOn;                // where on the thing itself, in meters
mat3 vTurn;              // from there to the world

vec2 folded(vec3 n) {
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    return n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.y < 0.0 ? -1.0 : 1.0);
}

vec2 folded2(vec2 p) {
    return vec2(hashed(p), hashed(p + 57.0));
}

// Moss painted on what lies under the tufts that stand there.
vec3 mossy(vec3 p, out float high, out vec3 lean) {
    vec3 fine;
    vec2 a = skin(TUFTS, p, 0.34, lean), b = skin(TUFTS, p + 1.7, 0.13, fine);
    lean = 0.9 * lean + 0.6 * fine;
    high = 0.55 * a.x + 0.45 * b.x;
    vec4 wide = noise_(p / 0.9, 0.9);
    vec3 c = mix(DARK[MOSS] * 0.55, PALE[MOSS], smoothstep(0.12, 0.72, high));
    c *= mix(vec3(0.74, 0.88, 1.20), vec3(1.18, 1.03, 0.82), smoothstep(0.35, 0.65, wide.b));
    // Some of it is another kind, or has dried.
    return mix(c, vec3(0.150, 0.120, 0.035) * (0.35 + high), 0.35 * smoothstep(0.60, 0.70, wide.a));
}

struct Coat { vec3 base; vec3 n; float gloss, open, through; };

// A leaf, from above or from `below`. `n` faces the eye.
Coat leaf(int kind, vec3 n, vec3 dir, float hue, bool below) {
    float which = clamp((fract(vTint.x) - 0.02) / 0.94, 0.0, 1.0), v = vTint.y, long_ = vTint.z, t = clamp(vTint.w, 0.0, 1.0), side_ = abs(v);
    vec4 kept = texelFetch(uFaces, ivec2(gl_FragCoord.xy), 0);
    float turn = kept.z > 5.0 ? kept.z - 10.0 : kept.z, half_ = max(kept.w, 0.001);
    mat3 f = framed(n);
    vec3 along = f[0] * cos(turn) + f[1] * sin(turn), across = cross(n, along) * (kept.z > 5.0 ? -1.0 : 1.0);
    vec3 ax = vTurn * gAcross, ay = vTurn * gUp;
    // How much of the leaf a point of the picture is.
    float pt = max(abs(dot(ax, along)), abs(dot(ay, along))) / long_, pv = max(abs(dot(ax, across)), abs(dot(ay, across))) / half_;
    float own = fract(which * 7.31 + hue * 3.7), other = fract(which * 23.7 + hue * 1.71), third = fract(which * 51.3 + hue * 11.1);
    vec2 on = vec2(v * half_, t * long_);
    vec3 dark = DARK[kind], pale = PALE[kind];
    vec4 cloud = noise_(vec3(on / 0.42, which * 5.0), 0.42);
    vec3 base = mix(dark, pale, clamp(own * 0.62 + 0.85 * (cloud.g - 0.42), 0.0, 1.0));
    base = greened(base, hue);
    bool plain = kind > CLAW && kind != STRAP;
    float old = smoothstep(0.90, 0.985, other) * float(plain), young = smoothstep(0.16, 0.0, other) * float(plain);
    base = mix(base, pale * vec3(1.42, 1.22, 0.80), young * 0.75);
    // A rib, and what leaves it on both sides with the skin arched up between:
    // as leaf.rs has them.
    float many = 0.0, lean = 0.0, rib = 0.0022, arch = 0.24, strong = 0.55;
    if (kind == EAR) { many = 8.0; lean = 0.34; rib = 0.0042; }
    else if (kind == BANANA) { many = 74.0; lean = 0.05; rib = 0.011; arch = 0.16; strong = 0.30; }
    else if (kind == SLIT) { many = 7.0; lean = 0.32; rib = 0.0040; strong = 0.42; }
    else if (kind == STRIPED) { many = 13.0; lean = 0.22; }
    else if (kind == PAINTED) { many = 6.0; lean = 0.30; }
    else if (kind == GINGER) { many = 26.0; lean = 0.30; arch = 0.12; strong = 0.25; }
    else if (kind == SHRUB) { many = 8.0; lean = 0.28; rib = 0.0013; }
    else if (kind == NEST) { many = 40.0; lean = 0.12; rib = 0.0055; arch = 0.14; }
    else if (kind == CREEPER) { many = 4.0; lean = 0.30; rib = 0.0010; }
    else if (kind == PALM || kind == FAN || kind == GRASS || kind == STRAP) { many = 1.0; lean = 0.0; rib = 0.0012; arch = 0.0; }
    float s = (t - lean * side_ * (1.0 - 0.25 * side_)) * many + 0.10 * sin(t * 19.0 + which * 9.0) + (v > 0.0 ? 0.0 : 0.37);
    if (many > 20.0) s += 0.22 * sin(t * many * 0.9 + own * 20.0);
    float to = s - floor(s + 0.5), blur = many * (pt + lean * pv), seen = smoothstep(0.75, 0.25, blur);
    // Veins get finer on their way out.
    float wide = 0.045 * (many > 20.0 ? 2.6 : 1.0) * (1.0 - 0.60 * side_) * clamp(0.0016 * many / long_ * 60.0, 0.4, 1.3);
    float vein = (1.0 - smoothstep(wide * 0.4, wide + blur * 0.5, abs(to))) * min(wide / max(blur * 0.5, 1e-4) + 0.25, 1.0) * float(many > 1.0) * smoothstep(1.0, 0.90, side_);
    float ribbed = 1.0 - smoothstep(0.35, 1.0, (side_ * half_) / (rib * (1.15 - t) + 0.35 * pv * half_ + 1e-5));
    vec2 tilt = vec2(0.0);                         // across, and along
    tilt.y += arch * sign(to) * pow(1.0 - 2.0 * abs(to), 1.6) * seen * smoothstep(0.02, 0.16, side_);
    tilt.x -= sign(v) * 0.55 * (1.0 - smoothstep(0.0, 3.2 * rib, side_ * half_)) * smoothstep(0.004, 0.0008, gPixel);
    // The net between them, finer and finer.
    float mesh = kind == EAR || kind == SLIT ? 0.270 : kind == BANANA ? 0.130 : kind == FERN ? 0.030 : 0.110;
    vec2 q = on / mesh + which * 7.0;
    if (many > 20.0 || kind == PALM || kind == GRASS || kind == STRAP) q.y *= 0.22;
    vec4 net = textureGrad(uSkins, vec3(q, NET), vec2(dot(ax, across), dot(ax, along)) / mesh, vec2(dot(ay, across), dot(ay, along)) / mesh);
    tilt += (net.gb * 2.0 - 1.0) * (kind == FERN ? 0.25 : 0.70) * (below ? 1.5 : 1.0);
    vec3 line = kind == EAR || kind == SHRUB || kind == CREEPER ? pale * 1.45 + vec3(0.030, 0.038, 0.012) : kind == NEST ? vec3(0.055, 0.032, 0.014) : kind == PAINTED ? base * 0.55 : pale * 1.25 + 0.010;
    base *= 0.62 + 0.78 * net.r;
    base = mix(base, line, 0.30 * net.a);
    base = mix(base, kind == NEST ? base * 0.75 : line, vein * strong);
    base = mix(base, line * 1.12, ribbed * 0.85);
    vein = max(vein, ribbed);
    float through = 0.90;
    if (kind == STRIPED) {
        // Pale feathers along the veins, and dark ones between.
        float d = abs(to), feather_ = smoothstep(0.30, 0.19 - 0.06 * net.r, d) * smoothstep(0.95, 0.72, side_ + 0.22 * hashed(vec2(floor(s + 0.5) + 40.0, which * 90.0))) * smoothstep(0.02, 0.10, side_);
        vec3 mark = hue > 0.55 ? vec3(0.50, 0.25, 0.27) : vec3(0.23, 0.38, 0.17);
        base = mix(base, mark, feather_ * 0.80);
        if (below) base = mix(vec3(0.120, 0.018, 0.050), vec3(0.200, 0.040, 0.085), net.r);
    } else if (kind == PAINTED) {
        // A red or a white heart that runs out into the green along the
        // veins, and is flecked.
        vec3 paint = hue < 0.45 ? vec3(0.40, 0.024, 0.050) : hue < 0.75 ? vec3(0.58, 0.22, 0.25) : vec3(0.50, 0.56, 0.42);
        float into = side_ * 0.72 + abs(t - 0.36) * 0.90 + 0.55 * (cloud.g - 0.45) + 0.22 * (net.r - 0.5) - 0.16 * vein;
        base = mix(paint * (0.78 + 0.42 * net.r), base, smoothstep(0.44, 0.60, into));
        base = mix(base, vec3(0.42, 0.016, 0.045), vein * 0.70);
        base = mix(base, paint * 1.1, 0.7 * smoothstep(0.62, 0.68, noise_(vec3(on / 0.055, which), 0.055).g) * smoothstep(0.75, 0.55, into));
        through = 0.75;
    } else if (kind == STRAP) {
        vec3 heart = hue < 0.35 ? vec3(0.52, 0.018, 0.018) : hue < 0.65 ? vec3(0.58, 0.13, 0.014) : vec3(0.46, 0.026, 0.110);
        base = mix(base, heart, smoothstep(0.40, 0.72, which + 0.10 * t));
        base = mix(base, base * 1.5 + 0.02, smoothstep(0.40, 0.5, abs(fract(v * 3.5) - 0.5)) * 0.30);
        through = 0.55;
    } else if (kind == CLAW) {
        base = mix(base, vec3(0.52, 0.24, 0.018), smoothstep(0.78, 1.0, max(side_, t)) * 0.8);
        through = 0.45;
    } else if (kind == PETAL) {
        base = mix(base, hue > 0.5 ? vec3(0.78, 0.27, 0.54) : base, 0.8) * (0.85 + 0.25 * net.r);
        base = mix(vec3(0.60, 0.024, 0.28), base, smoothstep(0.10, 0.34, t));
        through = 1.0;
    }
    float dry = 0.0;
    if (plain) {
        // Yellow first, then brown from the edge in, and spots with a pale
        // ring around.
        float edge_ = max(smoothstep(0.78, 1.0, side_), smoothstep(0.88, 1.0, t)) + 1.1 * (cloud.g - 0.5) + 0.35 * (net.r - 0.5);
        float ill = old + 0.55 * smoothstep(0.50, 0.90, own);
        base = mix(base, vec3(0.310, 0.250, 0.028), clamp(old * (0.40 + 0.55 * side_ + 1.1 * (cloud.a - 0.45)), 0.0, 0.85) * (1.0 - 0.6 * vein));
        dry = smoothstep(0.52, 0.92, edge_ * (0.52 + 0.62 * ill));
        float broad = float(kind != FERN && kind != GRASS && kind != PALM && kind != CREEPER);
        for (int i = 0; i < 2; i++) {
            float size = i == 0 ? 0.060 : 0.021;
            vec2 g = on / size + own * 13.0 + 7.0 * float(i), cell = floor(g), h = folded2(cell + floor(which * 97.0));
            float d = length(g - cell - 0.25 - 0.5 * h) + 0.30 * (noise_(vec3(g * 0.30, own), 3.3 * size).a - 0.45), r = 0.07 + 0.20 * h.y * h.y;
            float some = step(1.0 - 0.34 * ill - 0.05, h.x) * broad * smoothstep(0.30, 0.10, gPixel / size);
            base = mix(base, base * vec3(2.2, 1.7, 0.8), smoothstep(r * 2.1, r, d) * some * 0.55);
            dry = max(dry, smoothstep(r, r * 0.55, d) * some);
        }
        base = mix(base, mix(vec3(0.070, 0.036, 0.014), vec3(0.200, 0.125, 0.055), net.r), dry * 0.92);
        through *= 1.0 - 0.65 * dry;
        // What lives on old leaves: a film of green, and pale specks.
        float film = smoothstep(0.52, 0.72, cloud.b + 0.35 * ill - 0.12) * broad * (below ? 0.0 : 1.0);
        base = mix(base, vec3(0.060, 0.080, 0.045) + 0.35 * base, 0.45 * film);
    }
    // From beneath it is paler and dull, and its veins stand out.
    if (below) {
        base = mix(base, vec3(dot(base, vec3(0.3, 0.6, 0.1))) * vec3(1.05, 1.18, 0.95), 0.28) * 1.12;
        tilt = -tilt;
    }
    float gloss = kind == FERN || kind == GRASS || kind == PAINTED || kind == PETAL ? 0.30 : kind == EAR || kind == SLIT || kind == NEST || kind == CLAW || kind == STRAP ? 0.85 : 0.62;
    // Water stands on it in beads, runs together, and has wetted it in
    // streaks.
    float wet = smoothstep(0.35, 0.75, noise_(vec3(on.x / 0.30, on.y / 0.85 - 0.05 * uSecs * (0.3 + uRain), which * 3.0), 0.30).a + 0.35 * uRain);
    gloss = mix(gloss, 1.0, 0.45 * wet) * (1.0 - 0.70 * dry) * (below ? 0.40 : 1.0) * (0.55 + 0.90 * net.r);
    if (!below && kind != FERN && kind != GRASS && kind != PETAL && kind != PALM) {
        float size = 0.170;
        vec4 bead = textureGrad(uSkins, vec3(on / size + own * 3.0, BEADS), vec2(dot(ax, across), dot(ax, along)) / size, vec2(dot(ay, across), dot(ay, along)) / size);
        float there = bead.a * smoothstep(0.40, 0.62, noise_(vec3(on / 0.50 + 0.3, own), 0.50).g + 0.22);
        tilt = mix(tilt, (bead.gb * 2.0 - 1.0) * 2.6, there);
        gloss = mix(gloss, 1.15, there);
        base *= 1.0 - 0.18 * there;
    }
    Coat c;
    c.base = base;
    // The sheets lean the way they rise.
    c.n = normalize(n - across * tilt.x - along * tilt.y);
    c.gloss = gloss;
    // Its own edge and what is folded down is not in the shapes far off.
    c.open = mix(1.0, 0.82 + 0.30 * net.r, 0.6);
    c.through = through;
    return c;
}

Coat wood(vec3 n, float hue) {
    vec3 lean, more, green;
    float open = vTint.y, high;
    // Fibers run along it: up a trunk, along a limb.
    vec3 p = vOn;
    vec2 a = skin(SPLITS, p, 0.46, lean), b = skin(SPLITS, p + 2.3, 0.17, more);
    vec4 wide = noise_(p / 1.7, 1.7), mid = noise_(p / 0.45 + 0.4, 0.45);
    float grain = 0.6 * a.x + 0.4 * b.x;
    vec3 base = mix(DARK[BARK] * 0.6, PALE[BARK], smoothstep(0.10, 0.85, 0.45 * open + 0.62 * grain));
    base *= mix(vec3(0.82, 0.92, 1.06), vec3(1.25, 1.0, 0.80), wide.g);
    // What runs down it has left its marks.
    vec4 ran = noise_(p * vec3(1.0, 1.0, 0.11) / 0.8, 0.8);
    base *= mix(0.42, 1.28, smoothstep(0.30, 0.64, 0.7 * ran.g + 0.3 * wide.a));
    // Lichen in rings, pale and gray green, and one that is rust red.
    float rag = 0.40 * (grain - 0.5);
    base = mix(base, vec3(0.270, 0.310, 0.235) * (0.55 + 0.75 * grain), 0.75 * smoothstep(0.585, 0.615, mid.a + 0.45 * (wide.b - 0.5) + rag));
    base = mix(base, vec3(0.330, 0.350, 0.300) * (0.6 + 0.6 * grain), 0.70 * smoothstep(0.66, 0.69, noise_(p / 0.7 + 0.8, 0.7).b + rag));
    base = mix(base, vec3(0.200, 0.075, 0.030) * (0.5 + 0.8 * grain), 0.55 * smoothstep(0.66, 0.72, wide.a + rag));
    // Moss where water runs down and stays.
    vec3 moss = mossy(p, high, green);
    float much = smoothstep(0.44, 0.62, 0.62 * wide.b + 0.38 * mid.g + 0.40 * max(n.z, 0.0) + 0.16 * exp(-max(vRest.z, 0.0) * 0.45) + 0.22 * (high - 0.5) + 0.20 * (open - 0.6) - 0.02);
    Coat c;
    c.base = mix(base, moss, much);
    lean = mix(1.35 * lean + 0.75 * more, 1.1 * green, much);
    // The hollow of the one that fell is rotten.
    float which = clamp((fract(vTint.x) - 0.02) / 0.94, 0.0, 1.0), rotten = smoothstep(0.14, 0.05, which);
    c.base = mix(c.base, mix(vec3(0.060, 0.030, 0.014), vec3(0.380, 0.235, 0.120), smoothstep(0.1, 0.9, open + 0.6 * (grain - 0.5))) * (0.35 + 0.85 * open), rotten);
    much *= 1.0 - rotten;
    c.n = normalize(n - vTurn * lean);
    c.gloss = mix(0.45 + 0.30 * smoothstep(0.55, 0.70, mid.b), 0.10, much);
    c.open = mix(0.35 + 0.65 * open, 0.55 + 0.45 * high, much) * (0.60 + 0.55 * grain);
    c.through = 0.25 * much;
    return c;
}

Coat stone(vec3 n) {
    vec3 lean, more, green;
    float high;
    vec2 a = skin(STONE, vOn, 0.60, lean), b = skin(STONE, vOn + 1.9, 0.19, more);
    vec4 wide = noise_(vOn / 1.1, 1.1), mid = noise_(vOn / 0.33 + 0.4, 0.33);
    float grain = 0.55 * a.x + 0.45 * b.x;
    vec3 base = mix(DARK[ROCK], PALE[ROCK], smoothstep(0.20, 0.78, grain + 0.45 * (mid.g - 0.5)));
    base *= mix(vec3(0.84, 0.92, 1.05), vec3(1.18, 1.0, 0.84), wide.g);
    base = mix(base, vec3(0.330, 0.350, 0.285) * (0.6 + 0.6 * grain), 0.75 * smoothstep(0.62, 0.65, mid.a + 0.30 * (wide.a - 0.5) + 0.35 * (grain - 0.5)) * smoothstep(0.05, 0.16, vRest.z));
    // The brook has kept it dark up to here, with a rim of weed.
    float wetted = smoothstep(0.075, 0.015, vRest.z + 0.05 * (mid.g - 0.5));
    base *= mix(vec3(1.0), vec3(0.42, 0.44, 0.40), wetted);
    base = mix(base, vec3(0.040, 0.060, 0.014) * (0.5 + grain), 0.60 * smoothstep(0.05, -0.02, vRest.z) * smoothstep(0.35, 0.6, wide.b));
    vec3 moss = mossy(vOn, high, green);
    float much = smoothstep(0.34, 0.62, n.z * 0.62 + 0.60 * (wide.b - 0.5) + 0.35 * (high - 0.5) + 0.25 * (mid.g - 0.5) + 0.12) * smoothstep(0.03, 0.12, vRest.z);
    Coat c;
    c.base = mix(base, moss, much);
    c.n = normalize(n - vTurn * mix(1.5 * lean + 1.2 * more, 1.1 * green, much));
    c.gloss = mix(mix(0.35 + 0.35 * smoothstep(0.45, 0.65, wide.a), 1.0, wetted), 0.10, much);
    c.open = mix(0.50 + 0.55 * grain, 0.55 + 0.45 * high, much);
    c.through = 0.25 * much;
    return c;
}

Coat soil(vec3 n) {
    vec3 lean, more, green;
    float high;
    // Bits of leaves over crumbs, washed clean down to the gravel where the
    // brook is.
    vec2 a = skin(DUFF, vRest, 0.62, lean), b = skin(DUFF, vRest + 1.3, 0.23, more);
    vec4 wide = noise_(vRest / 1.9, 1.9), mid = noise_(vRest / 0.5, 0.5);
    vec3 dead = mix(vec3(0.045, 0.025, 0.012), vec3(0.230, 0.135, 0.055), a.y * (0.4 + 0.7 * a.x));
    dead = mix(dead, vec3(0.170, 0.120, 0.060), 0.5 * step(0.8, a.y));
    vec3 base = mix(mix(DARK[SOIL] * 0.8, PALE[SOIL], b.x), dead, 0.80 * smoothstep(0.18, 0.34, a.x));
    base *= 0.55 + 0.70 * a.x;
    vec3 moss = mossy(vRest, high, green);
    float off = abs(vRest.x - course(vRest.y));
    float much = smoothstep(0.46, 0.60, wide.b + 0.35 * (high - 0.5) + 0.25 * (mid.g - 0.5) + 0.05) * smoothstep(0.06, 0.20, vRest.z);
    Coat c;
    c.base = mix(base, moss, much);
    lean = mix(0.95 * lean + 0.55 * more, 1.1 * green, much);
    vec3 gravel, fine;
    vec2 g = skin(GRAIN, vRest, 0.55, gravel), h = skin(STONE, vRest + 0.7, 0.30, fine);
    float bed = smoothstep(0.075, -0.01, vRest.z + 0.06 * (mid.g - 0.5));
    vec3 sand = mix(vec3(0.085, 0.062, 0.036), vec3(0.260, 0.205, 0.135), 0.6 * g.x + 0.4 * h.x) * (0.70 + 0.7 * wide.g);
    sand = mix(sand, sand * vec3(0.55, 0.62, 0.45), smoothstep(0.45, 0.65, wide.a));
    c.base = mix(c.base, sand, bed);
    c.n = normalize(n - mix(lean, 0.7 * gravel + 0.4 * fine, bed));
    float damp = smoothstep(0.12, 0.01, vRest.z);
    c.base *= 1.0 - 0.45 * damp;
    c.gloss = mix(mix(0.30, 0.10, much), 0.75, damp);
    c.open = mix(0.45 + 0.70 * a.x, 0.55 + 0.45 * high, much);
    c.through = 0.20 * much;
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vRest = place.xyz;
    vTint = texelFetch(uBase, at, 0);
    vec4 kept = texelFetch(uFaces, at, 0);
    bool ground = kept.w < -1.0;
    vOn = vRest;
    vTurn = mat3(1.0);
    float hue = 0.0;
    vec4 is = vec4(0.0), how = vec4(1.0);
    if (!ground) {
        // The same as in grow.vert.
        ivec2 which = ivec2(kept.xy + 0.5) * ivec2(1, 2);
        is = texelFetch(uPlaces, which, 0);
        how = texelFetch(uPlaces, which + ivec2(0, 1), 0);
        vTurn = turned(is, standing(how));
        hue = clamp(how.y / 9.0, 0.0, 1.0);
        vOn = (vRest - is.xyz) * vTurn + 7.0 * fract(how.y * 3.7);
    }
    vec3 off = vRest - uEye, dir = normalize(off), n = unfold(texelFetch(uFolded, at, 0).zw);
    gOut = n * vTurn;
    measure(off, n, vTurn);
    // Many pictures make one: each may be finer than its own points.
    gAcross *= 0.55;
    gUp *= 0.55;
    gPixel *= 0.65;
    int kind = ground ? SOIL : int(vTint.x);
    float which = clamp((fract(vTint.x) - 0.02) / 0.94, 0.0, 1.0);
    Coat c;
    if (kind == SOIL) c = soil(n);
    else if (kind == BARK) c = wood(n, hue);
    else if (kind == ROCK) c = stone(n);
    else if (kind == STALK) {
        // Green ones, and by their number old and woody.
        vec3 lean;
        vec2 a = skin(SPLITS, vOn, 0.12, lean);
        vec4 mid = noise_(vOn / 0.35, 0.35);
        vec3 green = greened(mix(DARK[STALK], PALE[STALK], fract(which * 7.3) * 0.6 + 0.6 * mid.g), hue);
        // Redder toward the foot, as many are.
        green = mix(green, vec3(0.170, 0.055, 0.030), 0.45 * smoothstep(0.55, 0.0, vTint.w) * smoothstep(0.45, 0.7, hue));
        vec3 wood_ = mix(vec3(0.040, 0.028, 0.018), vec3(0.200, 0.135, 0.080), a.x) * (0.7 + 0.6 * mid.b);
        // The stem of a banana is of old sheaths.
        if (which > 0.92) {
            // Streaks run up them, green within and brown where they end.
            vec4 streak = noise_(vOn * vec3(1.0, 1.0, 0.10) / 0.16, 0.16), stain = noise_(vOn * vec3(1.0, 1.0, 0.35) / 0.55, 0.55);
            wood_ = mix(vec3(0.085, 0.120, 0.026), vec3(0.200, 0.200, 0.060), smoothstep(0.30, 0.70, streak.g));
            float brown = clamp(1.5 * (0.95 - vTint.y) + 1.6 * (stain.a - 0.42) + 0.8 * (streak.b - 0.5) - 0.5 * vTint.w, 0.0, 1.0);
            wood_ = mix(wood_, mix(vec3(0.080, 0.044, 0.020), vec3(0.230, 0.140, 0.062), streak.a), brown) * (0.55 + 0.65 * a.x);
        }
        float woody = smoothstep(0.70, 0.74, which);
        c = Coat(mix(green * (0.90 + 0.18 * a.x), wood_, woody), normalize(n - vTurn * lean * mix(0.08, 1.1, woody)), mix(0.70, 0.35, woody), vTint.y, mix(0.35, 0.0, woody));
    } else if (kind == FUNGUS) {
        vec3 lean;
        vec2 a = skin(GRAIN, vOn, 0.10, lean);
        float t = vTint.w, thin = vTint.z;
        // Shelves in rings; caps that are clear at their rim.
        vec3 shelf = mix(DARK[FUNGUS], PALE[FUNGUS], smoothstep(0.1, 0.95, t + 0.10 * sin(t * 34.0 + 3.0 * which)));
        vec3 cap = mix(vec3(0.62, 0.42, 0.20), vec3(0.80, 0.70, 0.52), smoothstep(0.15, 0.9, t)) * mix(vec3(1.0), vec3(1.0, 0.72, 0.42), which);
        c = Coat(mix(shelf, cap, thin) * (0.85 + 0.25 * a.x), normalize(n - vTurn * lean * 0.35), mix(0.30, 0.75, thin), 0.35 + 0.65 * vTint.y, mix(0.10, 1.0, thin));
    } else if (kind == MOSS) {
        // One leaf of a tuft: dark at its foot, fresh at its tip.
        float t = vTint.w;
        vec4 wide = noise_(vRest / 0.9, 0.9);
        vec3 base = mix(DARK[MOSS] * 0.8, PALE[MOSS] * 1.15, smoothstep(0.25, 1.0, t)) * mix(vec3(0.74, 0.88, 1.20), vec3(1.18, 1.03, 0.82), smoothstep(0.30, 0.70, wide.b + 0.4 * (which - 0.5)));
        base = mix(base, vec3(0.180, 0.145, 0.040), 0.30 * smoothstep(0.60, 0.70, wide.a));
        c = Coat(base, n, 0.30, vTint.y, 0.80);
    } else if (kind == LITTER) {
        vec3 lean;
        vec2 a = skin(DUFF, vOn, 0.30, lean);
        float turn = fract(how.y * 1.7), side_ = abs(vTint.y);
        vec3 leafy = turn < 0.45 ? vec3(0.250, 0.140, 0.058) : turn < 0.75 ? vec3(0.150, 0.075, 0.034) : turn < 0.90 ? vec3(0.420, 0.300, 0.070) : vec3(0.300, 0.080, 0.025);
        // The large ones hang in long folds that have weathered.
        if (how.x > 0.5) leafy = mix(vec3(0.105, 0.062, 0.030), vec3(0.240, 0.165, 0.088), smoothstep(0.25, 0.75, noise_(vOn * vec3(1.0, 1.0, 0.06) / 0.30, 0.30).g)) * (0.75 + 0.5 * noise_(vOn / 1.1, 1.1).b);
        else leafy = mix(leafy, vec3(0.085, 0.045, 0.022), smoothstep(0.40, 0.62, noise_(vOn / 0.11, 0.11).g));
        float s = (vTint.w - 0.28 * side_) * 8.0, blur = gPixel * 60.0;
        float vein = max(smoothstep(0.10, 0.02, abs(fract(s) - 0.5)) * 0.5, smoothstep(0.09, 0.03, side_)) * smoothstep(0.5, 0.1, blur);
        c = Coat(leafy * (0.75 + 0.45 * a.x) * (1.0 + 0.35 * vein), normalize(n - vTurn * lean * 0.6), 0.45, 0.85, 0.35);
        // Long under water, it is slime.
        c.base *= mix(1.0, 0.5, smoothstep(0.02, -0.06, vRest.z));
    } else if (kind == PEBBLE) {
        vec3 lean;
        vec2 a = skin(STONE, vOn, 0.13, lean);
        vec3 tone = hue < 0.35 ? vec3(0.200, 0.175, 0.140) : hue < 0.6 ? vec3(0.110, 0.112, 0.108) : hue < 0.8 ? vec3(0.260, 0.160, 0.095) : vec3(0.370, 0.345, 0.295);
        vec3 base = tone * (0.55 + 0.75 * a.x);
        // Weed on those that have lain for long.
        base = mix(base, vec3(0.048, 0.062, 0.014) * (0.6 + 0.8 * a.x), 0.75 * smoothstep(0.47, 0.60, noise_(vRest / 1.3, 1.3).b) * smoothstep(-0.2, 0.7, n.z));
        c = Coat(base, normalize(n - vTurn * lean * 0.5), 0.9, 0.75 + 0.25 * a.x, 0.0);
    } else {
        c = leaf(kind, n, dir, hue, n.z < -0.05);
    }
    if (dot(c.n, dir) > 0.0) c.n = normalize(c.n - 1.02 * dot(c.n, dir) * dir);
    oBase = vec4(max(c.base, 0.0), clamp(c.through, 0.0, 1.0));
    oFaces = vec4(folded(c.n), clamp(c.gloss, 0.0, 1.2), clamp(c.open, 0.0, 1.0));
}
