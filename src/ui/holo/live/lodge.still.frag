// A room of logs with a stone fireplace, a window on the night and a chair
// to read in.
const float LOGS = 1.0, FLOOR = 2.0, BOARDS = 3.0, BEAM = 4.0, STONE = 5.0, FRAME = 6.0, HIDE = 7.0, WOOL = 8.0;
const float SKI = 9.0, IRON = 10.0, LAMP = 11.0, WAX = 12.0, RUG = 13.0, BILLET = 14.0, GREEN = 15.0, BULB = 16.0;
const float SOOT = 17.0, CLAY = 18.0, FLAME = 19.0, EMBER = 20.0, STRAP = 21.0, WICK = 22.0;

const vec3 LAMPS[3] = vec3[3](vec3(-1.95, 4.0, 2.72), vec3(2.02, 4.0, 2.72), vec3(0.0, 2.35, 3.05));
const vec3 CHAIR = vec3(2.72, 4.42, 0.0);

// Rounded stones of many sizes in mortar: how far a place is from the edge
// of its stone, and which it is.
vec2 cobbles(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    float a = 9.0, b = 9.0, which = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 g = vec2(x, y);
            float h = hash(i + g);
            vec2 d = g + 0.5 + 0.38 * (vec2(h, hash(i + g + 7.7)) * 2.0 - 1.0) - f;
            float r = max(abs(d.x) * 0.92, abs(d.y) * 1.08) * 0.55 + length(d) * 0.45;
            if (r < a) { b = a; a = r; which = h; }
            else b = min(b, r);
        }
    }
    return vec2(b - a, which);
}

vec2 stone_at(vec3 p) {
    vec3 off = p - vec3(HEARTH.x, FRONT, 0.0);
    vec2 on = off.y < 0.05 ? vec2(off.x, off.z) : vec2(off.y + 0.31, off.z);
    return cobbles(on * vec2(3.9, 5.2) + 3.0);
}

float roof(vec3 p) {
    // Two slopes that meet over the middle.
    return dot(vec2(abs(p.x), p.z - 4.62), -normalize(vec2(0.31, 1.0)));
}

float skis(vec3 p) {
    vec3 q = p - vec3(HEARTH.x, FRONT - 0.075, 2.62);
    float d = 9.0;
    for (int i = 0; i < 2; i++) {
        vec3 s = q;
        s.xz = turn(i == 0 ? 0.42 : -0.42) * s.xz;
        s.y += 0.02 * float(i) * 2.0;
        // Bent up at the tip.
        s.y += 0.16 * pow(max(s.z - 0.58, 0.0) / 0.32, 2.0);
        float wide = 0.040 * (1.0 - 0.75 * smoothstep(0.76, 0.93, s.z)) + 0.006 * abs(s.z);
        d = min(d, box(s, vec3(wide, 0.007, 0.92), 0.006));
    }
    return d * 0.8;
}

vec2 chair(vec3 p) {
    vec3 q = p - CHAIR;
    if (box(q - vec3(0.0, 0.0, 0.55), vec3(0.62, 0.62, 0.70), 0.0) > 0.25) return vec2(box(q - vec3(0.0, 0.0, 0.55), vec3(0.62, 0.62, 0.70), 0.0) - 0.05, HIDE);
    q.xy = turn(0.62) * q.xy;
    float soft = 0.006 * block(q * 1.7).b;
    float d = box(q - vec3(0.0, 0.02, 0.36), vec3(0.33, 0.34, 0.11), 0.06);
    d = melt(d, box(q - vec3(0.0, -0.02, 0.47), vec3(0.29, 0.31, 0.075), 0.06), 0.02);
    // The back leans, and has wings.
    vec3 b = q - vec3(0.0, 0.34, 0.72);
    b.yz = turn(0.20) * b.yz;
    float back = box(b, vec3(0.36, 0.085, 0.44), 0.075);
    float hollow = 0.012 * smoothstep(0.03, 0.0, length(mod(b.xz + vec2(0.0, 0.07), vec2(0.17, 0.17)) - 0.085)) * step(b.y, 0.0);
    back += hollow;
    float wing = box(vec3(abs(b.x) - 0.36, b.y + 0.12, b.z - 0.10), vec3(0.045, 0.16, 0.24), 0.044);
    back = melt(back, wing, 0.05);
    d = min(d, back);
    vec3 a = vec3(abs(q.x) - 0.40, q.y - 0.02, q.z - 0.42);
    float arm = min(box(a - vec3(0.0, 0.0, -0.08), vec3(0.07, 0.34, 0.20), 0.05), rod(a, vec3(0.0, -0.30, 0.17), vec3(0.0, 0.30, 0.17), 0.085));
    d = min(d, arm);
    d -= soft;
    vec2 best = vec2(d * 0.85, HIDE);
    vec3 l = vec3(abs(q.x) - 0.32, abs(q.y) - 0.28, q.z);
    best = nearer(best, vec2(rod(l, vec3(0.0, 0.0, 0.24), vec3(0.03, 0.03, 0.0), 0.024), BEAM));
    // A knitted throw over the back and one arm.
    vec3 w = q - vec3(-0.12, 0.0, 0.0);
    float over = max(d - 0.017 - 0.006 * sin(w.x * 46.0 + 2.0 * sin(w.z * 5.0)), box(b - vec3(-0.10, -0.03, 0.12), vec3(0.20, 0.20, 0.43), 0.02));
    best = nearer(best, vec2(over * 0.75, WOOL));
    return best;
}

vec2 lantern(vec3 p, vec3 at) {
    vec3 q = p - at;
    float far = length(q - vec3(0.0, 0.0, 0.10)) - 0.32;
    if (far > 0.25 && length(q.xy) > 0.2) return vec2(min(far, length(q.xy) - 0.012), IRON);
    vec3 a = abs(q);
    float bars = max(box2(vec2(max(a.x, a.y) - 0.078, min(a.x, a.y) - 0.078), vec2(0.007)), a.z - 0.13);
    float lid = box(q - vec3(0.0, 0.0, -0.135), vec3(0.092, 0.092, 0.010), 0.004);
    float slope = max(max(a.x, a.y) * 0.80 + (q.z - 0.215) * 0.60, 0.128 - q.z);
    float hook = max(length(q.xy) - 0.006, 0.0 - q.z);
    float d = min(min(bars, lid), min(slope, hook));
    vec2 best = vec2(d, IRON);
    best = nearer(best, vec2(rod(q, vec3(0.0, 0.0, -0.125), vec3(0.0, 0.0, -0.035), 0.028), WAX));
    if (leg >= 0) {
        vec3 f = (q - vec3(0.0, 0.0, 0.012)) / vec3(1.0, 1.0, 2.1);
        best = nearer(best, vec2((length(f) - 0.019) * 0.9, LAMP));
    }
    return best;
}

// Twigs of spruce with small lights in them, along the beam over the fire.
vec2 garland(vec3 p) {
    vec3 q = p - vec3(HEARTH.x, FRONT - 0.17, 1.69);
    float sag = 0.055 * cos(q.x * 5.6);
    float d = box(q - vec3(0.0, 0.0, 0.0), vec3(1.12, 0.12, 0.17), 0.0);
    if (d > 0.12) return vec2(d, GREEN);
    vec4 b = block(vec3(q.x, q.y, q.z) * 2.6);
    float twig = length(vec2(q.y, q.z + sag)) - 0.055;
    twig = max(twig - 0.050 * (b.g - 0.30) - 0.022 * sin(q.x * 90.0 + 26.0 * q.z) * sin(q.y * 80.0 + q.z * 50.0), abs(q.x) - 1.06);
    vec2 best = vec2(twig * 0.5, GREEN);
    float at = clamp(floor(q.x / 0.13 + 0.5), -8.0, 8.0);
    vec3 l = q - vec3(at * 0.13, -0.075 + 0.02 * sin(at * 2.1), -0.055 * cos(at * 0.13 * 5.6) + 0.045 * sin(at * 3.7));
    return nearer(best, vec2(length(l) - 0.0125, BULB));
}

vec2 hearth(vec3 p) {
    vec3 q = p - vec3(HEARTH.x, 0.0, 0.0);
    float near = box(q - vec3(0.0, 5.2, 2.2), vec3(1.25, 0.75, 2.4), 0.0);
    if (near > 0.3) return vec2(near - 0.1, STONE);
    vec2 best = vec2(9.0, STONE);
    // The breast, narrower above the beam.
    float half_ = mix(0.98, 0.74, smoothstep(1.62, 2.10, q.z));
    float d = box(q - vec3(0.0, 5.45, 2.3), vec3(half_, 5.45 - FRONT, 2.4), 0.03) * 0.92;
    // The opening, arched a little.
    float arch = 1.16 - 0.32 * q.x * q.x;
    float hole = max(box2(vec2(q.x, q.z - 0.78), vec2(0.56, 0.50)), q.z - arch);
    float cave = max(hole, max(FRONT - 0.2 - q.y, q.y - 5.50));
    // The niche for wood beneath.
    float niche = max(box2(vec2(q.x, q.z - 0.13), vec2(0.62, 0.105)), max(3.0 - q.y, q.y - 5.25));
    float step_ = box(q - vec3(0.0, 4.72, 0.15), vec3(1.10, 0.36, 0.15), 0.02);
    d = min(d, step_);
    if (d < 0.08) {
        float edge = stone_at(p).x;
        d -= 0.034 * smoothstep(0.02, 0.30, edge) - 0.012 + 0.012 * block(p * 1.9).g;
    }
    float outer = d;
    d = max(max(d, -cave), -niche);
    best = vec2(d * 0.72, -cave > outer - 0.02 && q.y > FRONT + 0.05 ? SOOT : STONE);
    best = nearer(best, vec2(box(q - vec3(0.0, 4.60, 0.315), vec3(1.13, 0.30, 0.022), 0.012), SOOT + 0.5));
    // The beam over it.
    float beam = box(q - vec3(0.0, FRONT - 0.11, 1.52), vec3(1.16, 0.17, 0.085), 0.018) - 0.008 * block(vec3(p.x * 0.4, p.y * 3.0, p.z * 3.0)).b;
    best = nearer(best, vec2(beam * 0.9, BEAM));
    // Billets in the niche, their ends to the front.
    vec2 g = vec2(q.x, q.z - 0.055);
    for (int row = 0; row < 3; row++) {
        float r = float(row);
        vec2 c = g - vec2(0.05 * r, 0.078 * r);
        float k = clamp(floor(c.x / 0.098 + 0.5), -5.0, 5.0);
        float size = 0.043 + 0.006 * sin(k * 7.3 + r * 3.1);
        float billet = max(length(c - vec2(k * 0.098, 0.0)) - size, abs(q.y - 4.86 - 0.03 * sin(k * 5.1 + r)) - 0.34);
        best = nearer(best, vec2(billet, BILLET));
    }
    // The logs that burn, on their irons.
    vec3 f = p - HEARTH;
    vec2 logs = vec2(rod(f, vec3(-0.36, 0.02, -0.02), vec3(0.34, 0.10, 0.02), 0.062), EMBER);
    logs = nearer(logs, vec2(rod(f, vec3(-0.30, -0.13, -0.05), vec3(0.36, -0.10, -0.03), 0.070), EMBER));
    logs = nearer(logs, vec2(rod(f, vec3(-0.27, -0.10, 0.03), vec3(0.12, 0.12, 0.17), 0.050), EMBER));
    logs = nearer(logs, vec2(rod(f, vec3(0.30, -0.12, 0.04), vec3(-0.06, 0.12, 0.20), 0.046), EMBER));
    logs.x = (logs.x - 0.012 * block(p * 4.0).g) * 0.8;
    best = nearer(best, logs);
    best = nearer(best, vec2((f.z + 0.165 - 0.05 * exp(-8.0 * dot(f.xy, f.xy)) - 0.03 * block(p * 3.0).g) * 0.7 + max(abs(f.x) - 0.6, 0.0), EMBER + 0.5));
    vec3 iron = vec3(abs(f.x) - 0.30, f.y, f.z);
    best = nearer(best, vec2(min(rod(iron, vec3(0.0, -0.30, -0.10), vec3(0.0, 0.25, -0.10), 0.013), rod(iron, vec3(0.0, -0.30, -0.17), vec3(0.0, -0.31, 0.20), 0.013)), IRON));
    best.x = min(best.x, 9.0);
    // Candles on the beam.
    for (int i = 0; i < 3; i++) {
        vec3 c = p - vec3(HEARTH.x + (i == 0 ? -0.88 : i == 1 ? 0.80 : 0.95), FRONT - 0.13, 1.605);
        float high = i == 0 ? 0.20 : i == 1 ? 0.24 : 0.15;
        best = nearer(best, vec2(rod(c, vec3(0.0), vec3(0.0, 0.0, high), 0.027), WAX));
        if (leg >= 0) best = nearer(best, vec2((length((c - vec3(0.0, 0.0, high + 0.058)) / vec3(1.0, 1.0, 2.3)) - 0.0105) * 0.9, WICK));
    }
    best = nearer(best, garland(p));
    best = nearer(best, vec2(skis(p), SKI));
    if (leg > 0) {
        // What a mirror sees of the fire, which itself is drawn later.
        best = nearer(best, vec2((length((f - vec3(0.0, 0.0, 0.18)) / vec3(1.15, 0.5, 1.0)) - 0.24) * 0.5, FLAME));
    }
    return best;
}

vec2 window(vec3 p) {
    vec3 q = p - PANE;
    float near = box(q, vec3(PANE_HALF.x + 0.2, 0.35, PANE_HALF.y + 0.2), 0.0);
    if (near > 0.3) return vec2(near - 0.1, FRAME);
    float rim = max(abs(box2(q.xz, PANE_HALF + 0.035)) - 0.062, abs(q.y + 0.02) - 0.115);
    vec2 g = vec2(abs(q.x) - 0.0, q.z - 0.30);
    float bars = max(min(abs(g.x) - 0.024, abs(g.y) - 0.022), max(box2(q.xz, PANE_HALF), abs(q.y) - 0.026));
    float sill = box(q - vec3(0.0, -0.14, -PANE_HALF.y - 0.07), vec3(PANE_HALF.x + 0.17, 0.17, 0.030), 0.01);
    return vec2(min(min(rim, bars), sill), FRAME);
}

vec2 scene(vec3 p) {
    // Nothing goes on behind the wall, where the night is.
    float end = p.y - 5.96;
    vec2 best = vec2(max(p.z, end), FLOOR);
    // Logs, one on another, with a window cut into them.
    float lay = abs(fract(p.z / 0.27) - 0.5) * 0.27;
    float uneven = 0.010 * block(vec3(p.x * 0.35, floor(p.z / 0.27) * 0.37, p.y * 0.35)).b;
    float back = length(vec2(max(5.80 - p.y, 0.0) , lay)) - 0.150 - uneven;
    back = p.y > 5.80 ? lay - 0.150 : back;
    back = max(back, end);
    back = max(back, -box2(p.xz - PANE.xz, PANE_HALF + 0.03));
    best = nearer(best, vec2(back * 0.95, LOGS));
    float side = length(vec2(max(4.85 - abs(p.x), 0.0), lay)) - 0.150 - uneven;
    best = nearer(best, vec2(max(side * 0.95, end), LOGS + 0.5));
    float top = roof(p);
    if (top < 0.5) {
        float board = abs(fract(p.y / 0.19) - 0.5) * 0.19;
        best = nearer(best, vec2(max(top + 0.010 * smoothstep(0.088, 0.095, board), end), BOARDS));
        // Rafters under the boards.
        float raft = abs(mod(p.y - 0.35, 1.10) - 0.55) - 0.075;
        best = nearer(best, vec2(length(max(vec2(raft, top - 0.17), 0.0)) + min(max(raft, top - 0.17), 0.0) + max(end, 0.0), BEAM + 0.5));
    } else {
        best = nearer(best, vec2(top - 0.3, BOARDS));
    }
    // Beams across, and the one the roof hangs from.
    float tie = min(length(vec2(p.y - 4.05, p.z - 3.18)) , length(vec2(p.y - 2.35, p.z - 3.42))) - 0.125;
    tie -= 0.012 * block(vec3(p.x * 0.3, p.y * 1.5, p.z * 1.5)).b;
    best = nearer(best, vec2(tie * 0.95, BEAM));
    best = nearer(best, vec2(box(vec3(p.x, 0.0, p.z - 4.36), vec3(0.11, 1.0, 0.16), 0.02), BEAM + 0.5));
    best = nearer(best, hearth(p));
    best = nearer(best, window(p));
    best = nearer(best, chair(p));
    for (int i = 0; i < 3; i++) best = nearer(best, lantern(p, LAMPS[i]));
    // A rug, and a small table with a mug.
    best = nearer(best, vec2(box(p - vec3(-0.2, 4.15, 0.0), vec3(2.05, 0.80, 0.016 + 0.004 * block(p * 5.0).g), 0.01), RUG));
    vec3 t = p - vec3(3.50, 4.05, 0.0);
    float table = min(max(length(t.xy) - 0.21, abs(t.z - 0.50) - 0.022), rod(t, vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, 0.48), 0.035));
    best = nearer(best, vec2(table, BEAM));
    vec3 m = t - vec3(-0.05, -0.05, 0.575);
    float mug = max(abs(length(m.xy) - 0.040) - 0.005, abs(m.z) - 0.050);
    mug = min(mug, max(length(m.xy) - 0.040, abs(m.z + 0.02) - 0.028));
    mug = min(mug, length(vec2(length(m.xz - vec2(0.052, 0.0)) - 0.024, m.y)) - 0.006);
    return nearer(best, vec2(mug, CLAY));
}

// Stars of eight petals in a knit, as they are worn in the north.
float knit(vec2 at) {
    vec2 c = mod(floor(at), vec2(20.0, 22.0)) - vec2(10.0, 9.0);
    vec2 a = abs(c);
    float u = max(a.x, a.y), v = min(a.x, a.y);
    float star = step(1.0, v) * step(v, 4.0) * step(1.0, u - v) * step(u - v, 4.0);
    float band = step(10.5, c.y) * mod(c.x + c.y, 2.0);
    float dots = step(9.0, a.x) * step(a.x + a.y * 1.0, 11.0);
    return clamp(star + band + dots, 0.0, 1.0);
}

vec3 wood(vec3 p, vec3 dark, vec3 light, float along) {
    // The grain runs with x.
    float a = block(vec3(p.x * 0.16 + along, p.y * 1.7, p.z * 1.7)).b;
    float ring = fract(a * 6.0 + 2.0 * p.z);
    float fine = block(vec3(p.x * 0.9, p.y * 13.0, p.z * 13.0) + along).g;
    return mix(dark, light, clamp(0.25 + 0.5 * smoothstep(0.0, 0.7, ring) * smoothstep(1.0, 0.8, ring) + 0.55 * (fine - 0.4) + 0.5 * (a - 0.5), 0.0, 1.0));
}

Stuff stuff(float what, vec3 p, inout vec3 n, vec3 dir) {
    float kind = floor(what), half_ = what - kind;
    Stuff s = Stuff(vec3(0.5), vec3(0.0), 0.0, 1.0);
    if (kind == LOGS) {
        vec3 q = half_ > 0.2 ? p.yxz : p;
        float which = floor(p.z / 0.27);
        s.base = wood(vec3(q.x, q.y, q.z), vec3(0.17, 0.075, 0.028), vec3(0.50, 0.27, 0.115), which * 0.37) * (0.82 + 0.3 * hash(vec2(which, 3.0)));
        float seam = abs(fract(p.z / 0.27) - 0.5) * 0.27;
        s.base = mix(s.base, vec3(0.12, 0.085, 0.055), smoothstep(0.118, 0.130, seam));
        s.gloss = 0.025; s.rough = 0.35;
    } else if (kind == FLOOR) {
        float plank = floor(p.x / 0.17);
        float end = floor(p.y / 1.9 + hash(vec2(plank, 1.0)));
        s.base = wood(vec3(p.y, p.x + 3.0 * plank, 0.2 * end), vec3(0.15, 0.065, 0.026), vec3(0.42, 0.215, 0.09), hash(vec2(plank, end)) * 7.0) * (0.7 + 0.5 * hash(vec2(end, plank)));
        float gap = abs(fract(p.x / 0.17) - 0.5);
        s.base *= 1.0 - 0.8 * smoothstep(0.482, 0.497, gap);
        s.gloss = 0.055; s.rough = 0.10 + 0.10 * block(p * 2.0).g;
    } else if (kind == BOARDS) {
        float board = floor(p.y / 0.19);
        s.base = wood(vec3(p.x, p.y, p.z), vec3(0.20, 0.095, 0.038), vec3(0.50, 0.28, 0.125), board * 0.71) * (0.75 + 0.4 * hash(vec2(board, 2.0)));
    } else if (kind == BEAM) {
        vec3 q = half_ > 0.2 ? p.xzy : p;
        s.base = wood(q, vec3(0.085, 0.036, 0.015), vec3(0.30, 0.145, 0.058), 3.3);
        s.gloss = 0.02; s.rough = 0.3;
    } else if (kind == STONE) {
        vec2 c = stone_at(p);
        vec3 gray = mix(vec3(0.20, 0.185, 0.17), vec3(0.46, 0.42, 0.37), fract(c.y * 7.7));
        gray = mix(gray, vec3(0.36, 0.27, 0.20), step(0.72, fract(c.y * 3.1)) * 0.8);
        gray *= 0.72 + 0.6 * block(p * 2.1).g;
        s.base = mix(vec3(0.13, 0.115, 0.10), gray, smoothstep(0.02, 0.09, c.x));
    } else if (kind == SOOT) {
        s.base = half_ > 0.2 ? vec3(0.14, 0.135, 0.13) * (0.6 + 0.8 * block(p * 1.3).g) : vec3(0.050, 0.034, 0.026) * (0.4 + 1.2 * block(p * 2.0).g);
        s.gloss = half_ > 0.2 ? 0.04 : 0.0; s.rough = 0.25;
    } else if (kind == FRAME) {
        s.base = wood(p.zyx, vec3(0.13, 0.055, 0.022), vec3(0.36, 0.18, 0.075), 5.0);
        s.gloss = 0.03; s.rough = 0.2;
    } else if (kind == HIDE) {
        float worn = block(p * 1.1).b;
        s.base = mix(vec3(0.115, 0.036, 0.014), vec3(0.33, 0.125, 0.045), clamp(worn * 1.2 - 0.1, 0.0, 1.0));
        n = normalize(n + 0.10 * (block(p * 9.0).gba - 0.5));
        s.gloss = 0.045; s.rough = 0.28;
    } else if (kind == WOOL) {
        vec3 q = p - CHAIR;
        q.xy = turn(0.62) * q.xy;
        float on = knit(vec2(q.x * 88.0, (q.z + q.y * 0.6) * 88.0));
        s.base = mix(vec3(0.42, 0.030, 0.028), vec3(0.80, 0.74, 0.62), on) * (0.75 + 0.4 * block(p * 11.0).g);
    } else if (kind == RUG) {
        vec2 q = p.xy - vec2(-0.2, 4.15);
        float on = knit(q * 24.0 + vec2(4.0, 2.0));
        float edge = step(0.70, abs(q.y)) + step(1.94, abs(q.x));
        s.base = mix(vec3(0.33, 0.028, 0.030), vec3(0.70, 0.62, 0.48), on);
        s.base = mix(s.base, vec3(0.06, 0.055, 0.075), clamp(edge, 0.0, 1.0)) * (0.7 + 0.5 * block(p * 13.0).g);
    } else if (kind == SKI) {
        s.base = wood(p.zxy, vec3(0.30, 0.13, 0.045), vec3(0.62, 0.34, 0.14), 1.0);
        s.base = mix(s.base, vec3(0.36, 0.035, 0.03), smoothstep(0.05, 0.04, abs(length(p - vec3(HEARTH.x, FRONT, 2.62)) - 0.62)));
        s.gloss = 0.06; s.rough = 0.12;
    } else if (kind == IRON) {
        s.base = vec3(0.028); s.gloss = 0.12; s.rough = 0.35;
    } else if (kind == LAMP) {
        s.base = vec3(0.0); s.glow = vec3(15.0, 8.2, 3.3);
    } else if (kind == WICK) {
        s.base = vec3(0.0); s.glow = vec3(13.0, 7.0, 2.7);
    } else if (kind == WAX) {
        s.base = vec3(0.80, 0.70, 0.54); s.glow = vec3(0.20, 0.10, 0.03);
    } else if (kind == BULB) {
        s.base = vec3(0.0); s.glow = vec3(9.0, 4.8, 1.7);
    } else if (kind == GREEN) {
        s.base = mix(vec3(0.016, 0.045, 0.018), vec3(0.055, 0.12, 0.045), block(p * 6.0).g);
    } else if (kind == BILLET) {
        float ring = block(vec3(p.x, 0.0, p.z) * 6.0).b;
        s.base = abs(n.y) > 0.6 ? mix(vec3(0.42, 0.25, 0.12), vec3(0.62, 0.42, 0.22), ring) : vec3(0.13, 0.085, 0.05);
    } else if (kind == CLAY) {
        s.base = vec3(0.62, 0.60, 0.54); s.gloss = 0.05; s.rough = 0.05;
    } else if (kind == FLAME) {
        s.base = vec3(0.0); s.glow = uLayer > 0 ? vec3(9.0, 3.4, 0.7) * 0.5 : vec3(0.0);
    } else if (kind == EMBER) {
        float hot = smoothstep(0.60, 0.92, block(p * 7.0 + 0.2).g) * (half_ > 0.2 ? exp(-9.0 * dot(p.xy - HEARTH.xy, p.xy - HEARTH.xy)) : 0.8);
        s.base = vec3(0.045, 0.032, 0.026);
        s.glow = vec3(3.4, 0.62, 0.07) * hot;
    }
    return s;
}

vec3 lamps(vec3 p, vec3 n) {
    vec3 to, light;
    float fall = 0.0;
    if (uLayer == 0) {
        float pick = rnd() * 5.0;
        if (pick < 3.0) {
            to = LAMPS[int(pick)] + any_way() * 0.03 + vec3(0.0, 0.0, 0.03);
            light = vec3(1.0, 0.63, 0.33) * 1.5 * 5.0;
        } else if (pick < 4.0) {
            // The lights along the beam over the fire.
            to = vec3(HEARTH.x + (rnd() * 2.0 - 1.0) * 1.0, FRONT - 0.30, 1.72);
            light = vec3(1.0, 0.60, 0.28) * 0.42 * 5.0;
        } else {
            // The night comes in cold.
            to = PANE + vec3((rnd() * 2.0 - 1.0) * PANE_HALF.x, 0.10, (rnd() * 2.0 - 1.0) * PANE_HALF.y);
            vec3 way = normalize(to - p);
            light = vec3(0.24, 0.40, 0.80) * 3.4 * max(way.y, 0.0) * 5.0;
        }
    } else {
        // Two halves of the fire, which flare up in turn.
        vec3 r = any_way() * pow(rnd(), 0.33);
        to = HEARTH + (uLayer == 1 ? vec3(-0.13, -0.10, 0.20) : vec3(0.14, -0.06, 0.32)) + r * vec3(0.13, 0.09, 0.13);
        light = vec3(1.0, 0.44, 0.145) * (p.y > FRONT ? 2.4 : 7.0);
    }
    vec3 way = to - p;
    float far = dot(way, way);
    fall = max(dot(n, way) / sqrt(far), 0.0) / (far + (uLayer == 0 ? 0.03 : 0.55));
    if (fall * max(light.r, light.b) < 0.0008) return vec3(0.0);
    return light * fall * clear(p, to);
}

vec3 beyond(vec3 dir) {
    return vec3(0.0);
}

float mark(float what, vec3 p) {
    return 0.0;
}
