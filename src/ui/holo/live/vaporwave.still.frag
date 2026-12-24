// Marble, palms and polished shapes on a floor that mirrors them, in the
// colors of a summer that never was.
const float FLOOR = 1.0, MARBLE = 2.0, TRUNK = 3.0, FROND = 4.0, CHROME = 5.0, TUBE = 6.0, TILE = 7.0, GEM = 8.0;

float pillar(vec3 p, float high, bool broken) {
    float r = length(p.xy);
    if (r > 1.3) return r - 1.0;
    float a = atan(p.y, p.x), slim = 0.36 - 0.05 * p.z / high;
    float flute = 0.030 * pow(abs(cos(a * 9.0)), 0.7);
    float top = broken ? high + 0.30 * (block(vec3(p.xy * 0.9, 0.3)).b - 0.5) * 2.0 + 0.35 * p.x : high;
    float d = max(r - slim + flute, p.z - top);
    d = min(d, max(length(vec2(max(r - 0.40, 0.0), p.z - 0.30)) - 0.075, -9.0));
    d = min(d, box(p - vec3(0.0, 0.0, 0.11), vec3(0.54, 0.54, 0.11), 0.015));
    if (!broken) {
        d = min(d, max(r - 0.33 - 0.55 * max(p.z - high + 0.34, 0.0), abs(p.z - high + 0.13) - 0.21));
        // The scrolls to both sides of its head.
        for (int i = 0; i < 2; i++) {
            vec2 s = vec2(p.x - (i == 0 ? -0.42 : 0.42), p.z - high - 0.03);
            float w = length(s), curl = abs(fract((w * 13.0 + (i == 0 ? 1.0 : -1.0) * atan(s.y, s.x) / TAU)) - 0.5);
            d = min(d, max(w - 0.19 - 0.010 * smoothstep(0.1, 0.4, curl), abs(p.y) - 0.40 + 0.022 * smoothstep(0.25, 0.05, curl)));
        }
        d = min(d, box(p - vec3(0.0, 0.0, high + 0.27), vec3(0.58, 0.52, 0.06), 0.012));
    }
    return d * 0.75;
}

vec2 palm(vec3 p, float high, float lean) {
    vec3 q = p;
    q.x -= lean * q.z * q.z / high;
    float r = length(q.xy);
    float d = max(r - 0.125 - 0.05 * exp(-q.z * 2.0) - 0.018 * smoothstep(0.2, 0.9, fract(q.z * 4.6)), q.z - high) * 0.8;
    vec2 best = vec2(d, TRUNK);
    vec3 c = p - vec3(lean * high, 0.0, high);
    float near = length(c - vec3(0.0, 0.0, -0.1)) - 2.6;
    if (near > 0.4) return nearer(best, vec2(near, FROND));
    float around = atan(c.y, c.x) / TAU;
    for (int k = 0; k < 3; k++) {
        float many = 6.0 + float(k), on = (around + 0.137 * float(k)) * many, which = floor(on);
        float h = hash(vec2(mod(which, many), float(k) + high)), off = (fract(on) - 0.5) * TAU / many;
        float flat_ = length(c.xy), x = flat_ * cos(off), y = flat_ * sin(off), long_ = 2.25 + 0.30 * h;
        float t = clamp(x / long_, 0.0, 1.0);
        float z = c.z - (0.95 - 0.62 * float(k)) * x + (0.50 - 0.06 * float(k)) * x * x * 0.62;
        // Leaflets hang from the rib to both sides.
        float wide = 0.44 * pow(max(sin(3.14159 * (0.10 + 0.88 * t)), 0.0), 0.7);
        z += 0.75 * abs(y);
        float comb = abs(fract((x - abs(y) * 0.75) * 9.5) - 0.5) / 9.5 - 0.024 * (1.0 - 0.6 * abs(y) / max(wide, 0.02));
        float leaf = max(max(abs(z) * 0.62 - 0.006, comb), max(abs(y) - wide, max(x - long_, 0.03 - x)));
        float rib = max(length(vec2(y, z)) - 0.020, max(x - long_, -x));
        best = nearer(best, vec2(min(leaf * 0.65, rib * 0.7), FROND));
    }
    return best;
}

vec2 scene(vec3 p) {
    vec2 best = vec2(p.z, FLOOR);
    // Steps of checkered tiles under the pillars.
    vec3 q = p - vec3(5.6, 10.5, 0.0);
    float steps_ = min(box(q - vec3(0.0, 0.0, 0.10), vec3(2.9, 2.3, 0.10), 0.01), box(q - vec3(0.0, 0.3, 0.30), vec3(2.4, 1.7, 0.11), 0.01));
    best = nearer(best, vec2(steps_, TILE));
    best = nearer(best, vec2(pillar(p - vec3(4.05, 10.1, 0.41), 4.15, false), MARBLE));
    best = nearer(best, vec2(pillar(p - vec3(7.0, 10.7, 0.41), 4.15, false), MARBLE));
    best = nearer(best, vec2(pillar(p - vec3(5.6, 9.6, 0.41), 1.35, true), MARBLE));
    best = nearer(best, vec2(pillar(p - vec3(-6.9, 11.5, 0.0), 2.3, true), MARBLE));
    // A drum that fell.
    vec3 f = p - vec3(-4.9, 9.7, 0.34);
    f.xy = turn(0.5) * f.xy;
    best = nearer(best, vec2(max(length(f.yz) - 0.35 + 0.025 * pow(abs(cos(atan(f.z, f.y) * 9.0)), 0.7), abs(f.x) - 0.55) * 0.8, MARBLE));
    best = nearer(best, palm(p - vec3(-7.6, 13.0, 0.0), 6.3, 0.13));
    best = nearer(best, palm(p - vec3(-8.8, 17.5, 0.0), 7.6, -0.08));
    best = nearer(best, palm(p - vec3(9.6, 15.5, 0.0), 7.0, -0.16));
    best = nearer(best, vec2(length(p - vec3(3.35, 7.4, 0.62)) - 0.62, CHROME));
    best = nearer(best, vec2(length(p - vec3(-3.55, 8.6, 2.95)) - 0.40, CHROME));
    vec3 g = p - vec3(-4.15, 7.3, 0.95);
    g.xy = turn(0.5) * g.xy;
    float gem = max(dot(abs(g), normalize(vec3(1.0, 1.0, 0.62))) - 0.52, -9.0);
    best = nearer(best, vec2(gem, GEM));
    vec3 r = p - RING;
    best = nearer(best, vec2(length(vec2(length(r.xz) - ROUND, r.y)) - 0.055, TUBE));
    return best;
}

vec3 dome(vec3 dir) {
    float up = max(dir.z, 0.0);
    vec3 c = mix(vec3(1.0, 0.25, 0.50), vec3(0.30, 0.07, 0.50), smoothstep(0.0, 0.26, up));
    return mix(c, vec3(0.035, 0.015, 0.14), smoothstep(0.16, 0.75, up));
}

Stuff stuff(float what, vec3 p, inout vec3 n, vec3 dir) {
    Stuff s = Stuff(vec3(0.75), vec3(0.0), 0.0, 1.0);
    if (what == FLOOR || what == CHROME) {
        s.gloss = 1.0;
    } else if (what == MARBLE) {
        float vein = abs(block(p * 0.21 + 0.13 * block(p * 0.7).b).b - 0.5);
        s.base = mix(vec3(0.42, 0.40, 0.50), vec3(0.86, 0.83, 0.86), smoothstep(0.0, 0.05, vein));
        s.gloss = 0.04; s.rough = 0.12;
    } else if (what == TILE) {
        vec2 c = floor(p.xy / 0.40 + 0.01);
        s.base = mod(c.x + c.y, 2.0) < 1.0 ? vec3(0.80, 0.78, 0.84) : vec3(0.05, 0.035, 0.09);
        s.gloss = 0.07; s.rough = 0.04;
    } else if (what == TRUNK) {
        s.base = vec3(0.20, 0.105, 0.13) * (0.7 + 0.6 * block(p * 3.0).g);
    } else if (what == FROND) {
        s.base = mix(vec3(0.020, 0.12, 0.13), vec3(0.06, 0.32, 0.27), block(p * 0.7).b);
    } else if (what == TUBE) {
        s.base = vec3(0.02);
    } else if (what == GEM) {
        s.base = vec3(0.16, 0.42, 0.55); s.gloss = 0.35; s.rough = 0.01;
    }
    return s;
}

vec3 lamps(vec3 p, vec3 n) {
    if (uLayer == 0) {
        // The glow of the floor's lines comes from below.
        return vec3(0.42, 0.06, 0.40) * (0.5 - 0.5 * n.z) * exp(-max(p.z, 0.0) * 0.30);
    }
    if (uLayer == 1) {
        vec3 way = normalize(SUN + any_way() * DISC);
        // It stands behind most of it: the light comes round from the side.
        way = normalize(way + vec3(0.10, -0.75, 0.10));
        float faces_ = max(dot(n, way), 0.0);
        return faces_ > 0.0 ? vec3(3.1, 1.02, 0.86) * faces_ * clear(p, p + way * 20.0) : vec3(0.0);
    }
    float a = rnd() * TAU;
    vec3 way = RING + vec3(cos(a), 0.0, sin(a)) * (ROUND - 0.10) + vec3(0.0, -0.10, 0.0) - p;
    float far = dot(way, way), faces_ = max(dot(n, way), 0.0) / sqrt(far);
    return faces_ > 0.0 ? vec3(1.5, 7.2, 8.4) * faces_ / (far + 0.5) * clear(p, p + way * 0.96) : vec3(0.0);
}

vec3 beyond(vec3 dir) {
    return uLayer == 0 ? dome(dir) * 0.62 : vec3(0.0);
}

float mark(float what, vec3 p) {
    return what == FLOOR ? 1.0 : what == CHROME ? 0.5 : what == TUBE ? 0.0 : 0.0;
}
