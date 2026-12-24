// A lounge in the nose of a ship: a round sunken seat, globes of light on
// thin rods, green things growing along the glass.
const float DECK = 1.0, COPPER = 2.0, WALL = 3.0, SEAT = 4.0, GLOBE = 5.0, TOP_ = 6.0, POT = 7.0, LEAF = 8.0, STRIP = 9.0, CARPET = 10.0, CUP = 11.0, PILLOW = 12.0;

const vec4 GLOBES[7] = vec4[7](vec4(-4.35, 6.4, 3.05, 0.24), vec4(-3.35, 5.2, 3.62, 0.17), vec4(4.25, 6.2, 3.20, 0.25), vec4(3.35, 5.0, 3.72, 0.17), vec4(-1.2, 7.4, 4.15, 0.19), vec4(1.35, 7.0, 4.25, 0.16), vec4(0.0, 1.2, 4.2, 0.20));

float ellipse(vec3 p, vec3 r) {
    float a = length(p / r);
    return a * (a - 1.0) / max(length(p / (r * r)), 1e-3);
}

vec2 plants(vec3 p, float a, float r) {
    // Tall leaves in a trough along the foot of the glass.
    float cell = 0.17, on = floor(a / cell), best = 9.0;
    for (int i = -1; i <= 1; i++) {
        float k = on + float(i), mid = (k + 0.5) * cell;
        vec3 h = hash3(vec2(k, 4.0));
        if (h.x < 0.12) continue;
        vec3 foot = vec3(sin(mid) * (r - 0.0), cos(mid) * r, 0.0);
        vec3 q = vec3((a - mid) * r, 0.0, p.z - 0.55);
        float out_ = length((p.xy - HUB.xy) / SPAN.xy) * 7.0 - 6.20;
        for (int l = 0; l < 5; l++) {
            float n = float(l), turn_ = n * 2.4 + 6.0 * h.y, long_ = 0.40 + 0.55 * fract(h.z * 5.0 + 0.37 * n);
            vec2 way = vec2(cos(turn_), sin(turn_) * 0.6);
            float z = clamp(q.z / long_, 0.0, 1.0);
            vec2 at = way * (0.08 + 0.36 * z * z) * long_;
            float wide = 0.050 * sin(3.14159 * pow(z, 0.7)) + 0.004;
            vec2 side_ = vec2(-way.y, way.x);
            vec2 d = vec2(q.x, out_) - at;
            float leaf = length(vec3(max(abs(dot(d, normalize(side_))) - wide, 0.0), dot(d, normalize(way)), max(q.z - long_, 0.0))) - 0.006;
            best = min(best, leaf);
        }
    }
    return vec2(best * 0.6, LEAF);
}

vec2 scene(vec3 p) {
    vec3 c = p - HUB;
    vec2 best = vec2(p.z, DECK);
    float skin = -shell(p);
    vec2 flat_ = c.xy / SPAN.xy;
    float a = atan(c.x, c.y), out_ = length(flat_) * 7.5;
    // The ribs over the glass: some that rise to the top, some around.
    if (skin < 1.0) {
        float up = c.z / SPAN.z;
        float many = 20.0, part = (fract(a / TAU * many + 0.5) - 0.5) / many * TAU * max(out_, 0.4);
        float rib = length(vec2(part, skin - 0.02)) - 0.075;
        float hoop = min(abs(up - 0.34), min(abs(up - 0.66), abs(up - 0.90))) * SPAN.z;
        rib = min(rib, length(vec2(hoop, skin - 0.01)) - 0.050);
        best = nearer(best, vec2(rib * 0.8, COPPER));
        // The wall under the glass, with a ledge that glows.
        float wall = max(skin - 0.10, p.z - 0.50);
        best = nearer(best, vec2(wall * 0.8, WALL));
        best = nearer(best, vec2(length(vec2(skin - 0.13, p.z - 0.52)) - 0.022, STRIP));
    } else {
        best = nearer(best, vec2(skin - 0.35, COPPER));
    }
    // The trough, and what grows in it.
    if (out_ > 5.4 && p.z < 2.2) {
        float trough = max(box2(vec2(out_ - 6.45, p.z - 0.27), vec2(0.27, 0.27)) - 0.02, -(box2(vec2(out_ - 6.45, p.z - 0.55), vec2(0.21, 0.10))));
        best = nearer(best, vec2(trough * 0.8, POT));
        vec2 green = plants(p, a, 6.3);
        best = nearer(best, vec2(max(green.x, 0.0) + max(p.z - 2.1, 0.0), LEAF));
    } else {
        best = nearer(best, vec2(max(5.75 - out_, 0.3) , LEAF));
    }
    // A long curved seat to each side, its back to the glass.
    vec2 s = vec2(length(c.xy - vec2(0.0, 0.2)) - 4.55, p.z);
    float ends = min(abs(abs(a) - 0.98) - 0.44, 9.0) * 4.5;
    float cushion = box2(s - vec2(-0.02, 0.36), vec2(0.36, 0.045)) - 0.07;
    float back = box2(turn(-0.16) * (s - vec2(0.42, 0.68)), vec2(0.045, 0.28)) - 0.085;
    float plinth = box2(s - vec2(0.02, 0.13), vec2(0.30, 0.13));
    float seam = 0.018 * smoothstep(0.05, 0.0, abs(fract(a / 0.20) - 0.5) * 0.20 * 4.5);
    float seat = melt(cushion, back, 0.05) + seam;
    seat = length(max(vec2(seat, ends), 0.0)) + min(max(seat, ends), 0.0) - 0.02;
    best = nearer(best, vec2(seat * 0.85, SEAT));
    best = nearer(best, vec2(max(plinth, ends + 0.06), COPPER));
    best = nearer(best, vec2(max(length(vec2(s.x + 0.29, s.y - 0.055)) - 0.014, ends + 0.10), STRIP));
    // Pillows, and low tables with a rim of copper.
    for (int i = 0; i < 4; i++) {
        float n = float(i), b = (i < 2 ? -1.0 : 1.0) * (0.82 + 0.42 * mod(n, 2.0));
        vec3 q = p - (vec3(sin(b) * 4.68, HUB.y + 0.2 + cos(b) * 4.68, 0.66));
        q.xy = turn(-b) * q.xy;
        q.yz = turn(0.35) * q.yz;
        q.xz = turn(0.25 * sin(n * 3.0)) * q.xz;
        float puff = 0.085 * (1.0 - pow(max(abs(q.x), abs(q.z)) / 0.25, 3.0) * 0.8);
        best = nearer(best, vec2(max(box(q, vec3(0.22, 0.05, 0.22), 0.04), abs(q.y) - max(puff, 0.01)) * 0.7, PILLOW + 0.1 * n));
    }
    for (int i = 0; i < 2; i++) {
        vec3 q = p - vec3(i == 0 ? -2.95 : 2.95, 5.15, 0.0);
        float r = length(q.xy);
        best = nearer(best, vec2(max(r - 0.52, abs(q.z - 0.47) - 0.018) - 0.008, TOP_));
        best = nearer(best, vec2(length(vec2(r - 0.53, q.z - 0.47)) - 0.022, COPPER));
        best = nearer(best, vec2(min(max(r - 0.045 - 0.20 * exp(-q.z * 9.0), q.z - 0.46), 9.0) * 0.8, COPPER));
        vec3 g = q - vec3(0.17, -0.12, 0.49);
        float glass = max(abs(length(g.xy) - 0.035 - 0.03 * g.z) - 0.004, abs(g.z - 0.07) - 0.07);
        best = nearer(best, vec2(glass * 0.9, CUP));
        vec3 l = q - vec3(-0.12, 0.10, 0.56);
        best = nearer(best, vec2(length(l) - 0.062, GLOBE + 0.5));
    }
    for (int i = 0; i < 7; i++) {
        vec4 g = GLOBES[i];
        vec3 q = p - g.xyz;
        if (leg >= 0) best = nearer(best, vec2(length(q) - g.w, GLOBE));
        best = nearer(best, vec2(max(length(q.xy) - 0.010, -q.z), COPPER));
        best = nearer(best, vec2(length(vec2(length(q.xy) - 0.055, q.z - g.w + 0.01)) - 0.02, COPPER));
    }
    // A round carpet, set into the deck.
    best = nearer(best, vec2(max(length(p.xy - vec2(0.0, 3.4)) - 3.15, p.z - 0.012), CARPET));
    return best;
}

Stuff stuff(float what, vec3 p, inout vec3 n, vec3 dir) {
    Stuff s = Stuff(vec3(0.5), vec3(0.0), 0.0, 1.0);
    if (what == DECK) {
        // Dark stone with threads of copper in it.
        vec2 q = p.xy - HUB.xy;
        float r = length(q), a = atan(q.x, q.y);
        float inlay = min(abs(fract(r * 0.8) - 0.5) / 0.8, abs(fract(a / TAU * 20.0) - 0.5) / 20.0 * TAU * r);
        s.base = mix(vec3(0.42, 0.20, 0.10), vec3(0.030, 0.036, 0.050) * (0.6 + 0.9 * block(p * 0.6).g), smoothstep(0.012, 0.018, inlay));
        s.gloss = 0.10; s.rough = 0.025;
    } else if (what == COPPER) {
        s.base = vec3(0.58, 0.27, 0.135); s.gloss = 0.42; s.rough = 0.22;
    } else if (what == WALL) {
        s.base = vec3(0.085, 0.13, 0.15); s.gloss = 0.03; s.rough = 0.3;
    } else if (what == SEAT) {
        s.base = vec3(0.018, 0.155, 0.165) * (0.75 + 0.5 * block(p * 4.0).g); s.gloss = 0.012; s.rough = 0.5;
    } else if (what > PILLOW - 0.05 && what < PILLOW + 0.5) {
        float k = floor((what - PILLOW) * 10.0 + 0.5);
        s.base = k == 0.0 ? vec3(0.62, 0.23, 0.055) : k == 1.0 ? vec3(0.62, 0.55, 0.43) : k == 2.0 ? vec3(0.55, 0.12, 0.09) : vec3(0.66, 0.40, 0.11);
        s.base *= 0.8 + 0.4 * block(p * 9.0).g;
    } else if (what == GLOBE) {
        s.base = vec3(0.02); s.glow = vec3(4.6, 2.75, 1.35) * (0.55 + 0.45 * max(-dot(n, dir), 0.0));
    } else if (what == GLOBE + 0.5) {
        s.base = vec3(0.02); s.glow = vec3(3.6, 1.75, 0.62);
    } else if (what == STRIP) {
        s.base = vec3(0.02); s.glow = vec3(3.4, 1.55, 0.55);
    } else if (what == TOP_) {
        s.base = vec3(0.055, 0.040, 0.035); s.gloss = 0.14; s.rough = 0.01;
    } else if (what == CUP) {
        s.base = vec3(0.45, 0.30, 0.10); s.gloss = 0.35; s.rough = 0.02;
    } else if (what == POT) {
        s.base = vec3(0.40, 0.37, 0.33);
    } else if (what == LEAF) {
        s.base = mix(vec3(0.020, 0.085, 0.035), vec3(0.085, 0.24, 0.075), block(p * 1.1).b); s.gloss = 0.03; s.rough = 0.2;
    } else if (what == CARPET) {
        // Waves of rust and sand, ring in ring.
        vec2 q = p.xy - vec2(0.0, 3.4);
        float r = length(q), wave = r * 2.6 + 0.35 * sin(atan(q.y, q.x) * 9.0);
        vec3 c = mix(vec3(0.33, 0.095, 0.050), vec3(0.50, 0.33, 0.17), smoothstep(0.35, 0.45, abs(fract(wave) - 0.5) * 2.0));
        s.base = mix(c, vec3(0.025, 0.12, 0.13), smoothstep(0.80, 0.9, abs(fract(wave * 0.5) - 0.5) * 2.0)) * (0.7 + 0.5 * block(p * 9.0).g);
    }
    return s;
}

vec3 lamps(vec3 p, vec3 n) {
    vec3 way, light;
    if (uLayer == 0) {
        float pick = rnd() * 10.0;
        if (pick < 7.0) {
            vec4 g = GLOBES[int(pick)];
            vec3 out_ = any_way();
            if (dot(out_, p - g.xyz) < 0.0) out_ = -out_;
            way = g.xyz + out_ * g.w - p;
            light = vec3(1.0, 0.62, 0.32) * 26.0 * g.w;
        } else {
            // The strip along the wall, on the side that is near.
            float a = (rnd() * 2.0 - 1.0) * 1.7;
            way = HUB + vec3(sin(a) * SPAN.x * 0.965, cos(a) * SPAN.y * 0.965, 0.0) - vec3(0.0, 0.0, 0.0) - p;
            light = vec3(1.0, 0.50, 0.20) * 7.5;
        }
    } else {
        // The stars that rush past, all around the glass.
        float a = (rnd() * 2.0 - 1.0) * 1.45, up = 0.12 + 0.80 * rnd();
        way = vec3(sin(a) * cos(up), cos(a) * cos(up), sin(up));
        float faces_ = max(dot(n, way), 0.0);
        float t = 0.0;
        return faces_ > 0.0 ? vec3(0.32, 0.62, 1.05) * 1.25 * faces_ * clear(p + n * 0.01, p + way * 16.0) : vec3(0.0);
    }
    float far = dot(way, way), faces_ = max(dot(n, way), 0.0) / sqrt(far);
    if (faces_ / (far + 0.1) < 0.0006) return vec3(0.0);
    return light * faces_ / (far + 0.12) * clear(p, p + way * 0.985);
}

vec3 beyond(vec3 dir) {
    return uLayer == 1 ? vec3(0.05, 0.10, 0.19) : vec3(0.0);
}

float mark(float what, vec3 p) {
    return 0.0;
}
