// A fjord in winter: fells across still water, spruces under snow and a
// cabin with its lamps lit.
const float SNOW = 1.0, WATER = 2.0, TREE = 3.0, PLANK = 4.0, ROOF = 5.0, GLASS = 6.0, TRIM = 7.0, POLE = 8.0;
const vec3 CABIN = vec3(-13.6, 27.5, 1.15);

float swell(vec2 p) {
    vec2 c = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hash(c), hash(c + vec2(1.0, 0.0)), f.x), mix(hash(c + vec2(0.0, 1.0)), hash(c + 1.0), f.x), f.y);
}

float rise(vec2 p, int fine) {
    // The near banks to both sides, the water between, the fells beyond.
    float out_ = abs(p.x + 1.0) - 7.0 - 0.10 * p.y - 2.2 * sin(p.y * 0.11 + 1.0) - 1.5 * sin(p.y * 0.05 + (p.x > 0.0 ? 2.0 : 0.0));
    float bank = -0.7 + 2.2 * smoothstep(-2.5, 7.0, out_) + 0.12 * max(out_ - 5.0, 0.0);
    bank += (block(vec3(p * 0.045, 0.2)).b - 0.5) * 0.9 * smoothstep(0.0, 5.0, out_);
    bank = mix(bank, -1.0, smoothstep(62.0, 92.0, p.y));
    float z = max(bank, -0.6);
    if (p.y > 200.0) {
        // Not from the block: its eight bits would show as steps up there.
        vec2 q = p / 1500.0 + vec2(3.4, 1.0);
        float h = 0.0, part = 0.62, was = 1.0;
        for (int i = 0; i < fine; i++) {
            float n = 1.0 - abs(2.0 * swell(q * 1.6 + 7.0 * float(i)) - 1.0);
            n = n * n * was;
            h += part * n;
            was = clamp(n * 1.6, 0.0, 1.0);
            part *= 0.47;
            q = turn(0.7) * q * 2.07;
        }
        // Lower in the middle, where the water goes on.
        float across = p.x / p.y + 0.05;
        float valley = 1.0 - exp(-across * across * 9.0);
        z = max(z, (h * 860.0 * (0.30 + 0.75 * valley) - 50.0) * smoothstep(240.0, 2600.0, p.y) - 2.0);
    }
    return z;
}

vec2 spruces(vec3 p) {
    // On both banks, one to a square.
    if (p.y > 95.0 || p.y < 4.0 || p.z > 14.0) return vec2(p.y > 95.0 ? 1e4 : max(max(4.0 - p.y, p.z - 13.0), 0.5), TREE);
    // None stand in the water, and a ray over it need not ask at every
    // square.
    float free = 2.2 + 0.10 * p.y - abs(p.x + 1.0);
    if (free > 0.4) return vec2(free, TREE);
    float side_ = 4.4;
    vec2 cell = floor(p.xy / side_), in_ = p.xy - (cell + 0.5) * side_;
    float edge = side_ * 0.5 - max(abs(in_.x), abs(in_.y)) + 0.35;
    vec3 h = hash3(cell + 0.5);
    vec2 at = (cell + 0.5) * side_ + (h.xy - 0.5) * 1.3;
    float out_ = abs(at.x + 1.0) - 8.6 - 0.10 * at.y - 2.2 * sin(at.y * 0.11 + 1.0) - 1.5 * sin(at.y * 0.05 + (at.x > 0.0 ? 2.0 : 0.0));
    bool by_cabin = length(at - CABIN.xy - vec2(1.5, -4.0)) < 7.8;
    if (out_ < 0.0 || h.z < 0.22 || by_cabin) return vec2(edge, TREE);
    float tall = 4.2 + 5.0 * h.z + 0.02 * at.y;
    return vec2(min(spruce(p - vec3(at, rise(at, 1) - 0.1), tall, h.x), edge), TREE);
}

vec2 cabin(vec3 p) {
    vec3 q = p - CABIN;
    q.xy = turn(-0.55) * q.xy;
    float near = box(q - vec3(0.0, 0.0, 2.0), vec3(3.4, 2.7, 3.2), 0.0);
    if (near > 1.0) return vec2(near - 0.5, PLANK);
    float gable = dot(vec2(abs(q.y), q.z - 4.05), normalize(vec2(0.80, 1.0)));
    float walls = max(box(q - vec3(0.0, 0.0, 1.5), vec3(2.6, 1.9, 2.6), 0.02), gable);
    walls += 0.012 * smoothstep(0.42, 0.5, abs(fract((abs(q.x) > 2.55 ? q.y : q.x) / 0.22) - 0.5));
    vec2 best = vec2(walls, PLANK);
    // What the winter left on the roof.
    float lies = 0.24 + 0.05 * sin(q.x * 2.0) + 0.07 * block(q * 0.3).b;
    float roof = max(abs(gable - 0.10 - lies * 0.5) - lies * 0.5, max(abs(q.x) - 3.0, abs(q.y) - 2.45));
    best = nearer(best, vec2(roof - 0.03, ROOF));
    best = nearer(best, vec2(max(abs(gable - 0.05) - 0.05, max(abs(q.x) - 2.95, abs(q.y) - 2.40)), TRIM));
    vec3 chimney = q - vec3(0.9, 0.4, 4.1);
    best = nearer(best, vec2(box(chimney, vec3(0.26, 0.26, 0.75), 0.02), POLE));
    best = nearer(best, vec2(box(chimney - vec3(0.0, 0.0, 0.84), vec3(0.32, 0.32, 0.13), 0.10), ROOF));
    // Windows on the long side and in the gable.
    vec3 w = vec3(abs(q.x + 0.1) - 1.25, q.y + 1.90, q.z - 1.45);
    best = nearer(best, vec2(box(w, vec3(0.48, 0.05, 0.55), 0.01), TRIM));
    best = nearer(best, vec2(box(w, vec3(0.41, 0.065, 0.48), 0.01), GLASS));
    vec3 g = vec3(q.x - 2.60, q.y, q.z - 1.55);
    best = nearer(best, vec2(box(g, vec3(0.05, 0.55, 0.60), 0.01), TRIM));
    best = nearer(best, vec2(box(g, vec3(0.065, 0.48, 0.53), 0.01), GLASS));
    vec3 bars = vec3(w.x, w.y, w.z);
    best = nearer(best, vec2(max(min(abs(w.x), abs(w.z)) - 0.022, box(w, vec3(0.43, 0.085, 0.50), 0.0)), TRIM));
    best = nearer(best, vec2(max(min(abs(g.y), abs(g.z)) - 0.022, box(g, vec3(0.085, 0.50, 0.55), 0.0)), TRIM));
    best.x *= 0.85;
    return best;
}

vec2 scene(vec3 p) {
    float land = p.z - rise(p.xy, 7);
    // Steep far off, gentle here.
    vec2 best = vec2(land * (p.y > 200.0 ? 0.50 : 0.85), SNOW);
    if (p.y > 95.0 && p.y < 230.0) best.x = min(max(land, 1.0), max(p.z, 0.0) + 1.0);
    // Far out it is only seen from the side, where a ray may go farther.
    best = nearer(best, vec2(p.y > 95.0 ? p.z * 7.0 : p.z, WATER));
    best = nearer(best, spruces(p));
    best = nearer(best, cabin(p));
    return best;
}

Stuff stuff(float what, vec3 p, inout vec3 n, vec3 dir) {
    Stuff s = Stuff(vec3(0.80, 0.85, 0.93), vec3(0.0), 0.0, 1.0);
    if (what == WATER) {
        // Smooth, but for a breath that draws what is in it long.
        vec2 q = p.xy * vec2(1.0, 0.45);
        float far = length(p - uEye);
        vec2 heave = vec2(block(vec3(q * 0.31, 0.3)).g, block(vec3(q * 0.31, 0.8)).g) - 0.45;
        n = normalize(vec3(heave * vec2(0.012, 0.030) / (1.0 + far * 0.004), 1.0));
        s.gloss = 1.0;
    } else if (what == SNOW) {
        if (p.y > 200.0) {
            float bare = smoothstep(0.74, 0.52, n.z + 0.35 * (block(p / 240.0).g - 0.5));
            s.base = mix(s.base, mix(vec3(0.055, 0.060, 0.075), vec3(0.15, 0.15, 0.17), block(p / 90.0).g), bare);
            // Woods along the shore.
            s.base = mix(s.base, vec3(0.018, 0.028, 0.030), smoothstep(210.0, 90.0, p.z + 110.0 * block(p / 330.0).g) * 0.93);
        } else {
            n = normalize(n + 0.10 * vec3(block(p * 0.9).ga - 0.45, 0.0));
        }
    } else if (what == TREE) {
        s.base = needles(p, n, 0.10);
    } else if (what == PLANK) {
        s.base = mix(vec3(0.33, 0.032, 0.022), vec3(0.46, 0.055, 0.035), block(p * vec3(1.0, 1.0, 0.2)).g);
    } else if (what == ROOF) {
        s.base = vec3(0.84, 0.88, 0.94);
    } else if (what == TRIM) {
        s.base = vec3(0.72, 0.70, 0.64);
    } else if (what == POLE) {
        s.base = vec3(0.16, 0.12, 0.10);
    } else if (what == GLASS) {
        s.base = vec3(0.02);
        s.glow = vec3(5.2, 2.6, 0.85) * (0.6 + 0.6 * block(p * 0.7).b);
    }
    return s;
}

vec3 lamps(vec3 p, vec3 n) {
    if (uLayer == 0) {
        if (rnd() < 0.5) {
            // The moon stands behind the eye.
            vec3 way = normalize(MOON + any_way() * 0.02);
            float faces_ = max(dot(n, way), 0.0);
            return faces_ > 0.0 ? 2.0 * vec3(0.135, 0.175, 0.27) * faces_ * clear(p, p + way * (p.y > 200.0 ? 900.0 : 45.0)) : vec3(0.0);
        }
        if (p.y > 80.0) return vec3(0.0);
        vec3 lamp = vec3(rnd() < 0.5 ? -1.35 : 1.15, -2.25, 1.45);
        if (rnd() < 0.33) lamp = vec3(3.0, 0.0, 1.55);
        lamp += (vec3(rnd(), rnd(), rnd()) - 0.5) * vec3(0.7, 0.1, 0.8);
        lamp.xy = lamp.xy * turn(-0.55);
        vec3 way = CABIN + lamp - p;
        float far = dot(way, way), faces_ = max(dot(n, way), 0.0) / sqrt(far);
        return faces_ > 0.0 ? 2.0 * vec3(3.4, 1.65, 0.52) * faces_ / (far + 0.3) * clear(p, p + way) : vec3(0.0);
    }
    // The lights in the sky are as wide as it is.
    vec3 way = normalize((uLayer == 1 ? vec3(-0.45, 0.42, 0.72) : vec3(0.55, 0.62, 0.62)) + any_way() * 0.42);
    float faces_ = max(dot(n, way), 0.0);
    vec3 hue = uLayer == 1 ? vec3(0.030, 0.21, 0.115) : vec3(0.075, 0.135, 0.17);
    return faces_ > 0.0 ? hue * faces_ * clear(p, p + way * (p.y > 200.0 ? 500.0 : 30.0)) : vec3(0.0);
}

vec3 beyond(vec3 dir) {
    if (uLayer == 0) return vec3(0.010, 0.017, 0.035);
    return (uLayer == 1 ? vec3(0.010, 0.055, 0.034) : vec3(0.022, 0.036, 0.048)) * max(dir.z, 0.0);
}

float mark(float what, vec3 p) {
    return what == WATER ? 1.0 : 0.0;
}
