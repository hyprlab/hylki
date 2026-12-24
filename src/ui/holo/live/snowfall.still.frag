// A path through old woods, everything on it under fresh snow.
const float SNOW = 1.0, TREE = 2.0, BOLE = 3.0, STONE = 4.0;
const vec3 SUN = vec3(0.330, 0.915, 0.205);

float trail(float y) {
    return 1.5 * sin(y * 0.115 + 0.5) + 0.9 * sin(y * 0.053);
}

float lies(vec2 p) {
    float off = p.x - trail(p.y);
    float z = 1.10 * smoothstep(0.7, 6.5, abs(off)) + 0.020 * p.y;
    z += (block(vec3(p * 0.040, 0.3)).b - 0.5) * 1.3 * smoothstep(0.6, 4.0, abs(off)) + (block(vec3(p * 0.21, 0.6)).b - 0.5) * 0.24;
    // Someone has walked here.
    float gait = p.y / 0.72, foot = floor(gait);
    vec2 print = vec2(off - (mod(foot, 2.0) * 2.0 - 1.0) * 0.13, (fract(gait) - 0.5) * 0.72);
    z -= 0.075 * smoothstep(1.0, 0.55, length(print / vec2(0.085, 0.19)));
    return z;
}

vec2 scene(vec3 p) {
    // Light from the sky need not find its way between the crowns.
    if (leg != 0 && p.z > 14.0) return vec2(1e3, SNOW);
    vec2 best = vec2((p.z - lies(p.xy)) * 0.80, SNOW);
    // Spruces, one to a square, none on the path.
    if (p.y > 2.0) {
        float side_ = 4.0;
        vec2 cell = floor(p.xy / side_), in_ = p.xy - (cell + 0.5) * side_;
        float edge = side_ * 0.5 - max(abs(in_.x), abs(in_.y)) + 0.35;
        vec3 h = hash3(cell + 0.5);
        vec2 at = (cell + 0.5) * side_ + (h.xy - 0.5) * 1.2;
        float off = abs(at.x - trail(at.y));
        float d = edge;
        if (p.z < 17.0 && off > 2.7 && h.z > 0.25 && at.y > (h.z > 0.72 ? 17.0 : 8.0)) {
            float tall = h.z > 0.72 ? 9.0 + 6.0 * h.x : 2.2 + 4.0 * h.z;
            d = min(d, spruce(p - vec3(at, lies(at) - 0.15), tall, h.x));
        }
        best = nearer(best, vec2(d, TREE));
    } else {
        best.x = min(best.x, 2.5 - p.y + 0.5);
    }
    // Old pines, bare far up, some of them near.
    float wide = 5.7;
    vec2 cell = floor((p.xy + vec2(1.9, 0.6)) / wide), in_ = p.xy + vec2(1.9, 0.6) - (cell + 0.5) * wide;
    vec3 h = hash3(cell + 90.5);
    float edge = wide * 0.5 - max(abs(in_.x), abs(in_.y)) + 0.4;
    vec2 at = (cell + 0.5) * wide - vec2(1.9, 0.6) + (h.xy - 0.5) * 2.6;
    float d = edge;
    if (abs(at.x - trail(at.y)) > 1.9 && h.z > 0.30 && at.y > 3.4) {
        vec3 q = p - vec3(at, lies(at));
        q.x += 0.035 * q.z * (h.x - 0.5) * 2.0;
        float r = length(q.xy), girth = 0.13 + 0.15 * h.y;
        float foot = girth * (1.0 - 0.018 * q.z) + 0.16 * exp(-max(q.z, 0.0) * 3.0);
        float bole = r - foot;
        if (bole < 0.12) {
            float a = atan(q.y, q.x);
            bole -= 0.030 * (block(vec3(a * 0.62, q.z * 0.16, h.z)).g - 0.35) + 0.012 * (block(vec3(a * 1.9, q.z * 0.6, h.x)).g - 0.3);
        }
        d = min(d, bole * 0.8);
        // A few dead limbs.
        for (int i = 0; i < 2; i++) {
            float n = float(i), b = TAU * fract(h.x * 5.0 + 0.37 * n), z = 2.3 + 2.4 * fract(h.y * 7.0 + 0.41 * n);
            vec3 way = vec3(cos(b), sin(b), 0.25);
            d = min(d, rod(q, vec3(0.0, 0.0, z), vec3(0.0, 0.0, z) + way * (0.7 + 0.8 * h.z), 0.022));
        }
    }
    best = nearer(best, vec2(d, BOLE));
    return best;
}

Stuff stuff(float what, vec3 p, inout vec3 n, vec3 dir) {
    Stuff s = Stuff(vec3(0.88, 0.90, 0.94), vec3(0.0), 0.0, 1.0);
    if (what == SNOW) {
        n = normalize(n + 0.16 * vec3(block(p * 1.7).ga - 0.45, 0.0));
        float glint = step(0.988, hash(floor(p.xy * 190.0))) * exp(-length(p - uEye) * 0.12);
        s.glow = uLayer == -1 ? vec3(0.55, 0.62, 0.75) * glint * step(rnd(), 0.6) : vec3(0.0);
    } else if (what == TREE) {
        s.base = needles(p, n, 0.16);
    } else {
        // Snow has blown against one side.
        float crack = block(vec3(atan(n.y, n.x) * 0.62, p.z * 0.16, 0.4)).g;
        s.base = mix(vec3(0.040, 0.028, 0.022), vec3(0.20, 0.125, 0.080), crack) * (0.8 + 0.25 * smoothstep(1.0, 6.0, p.z));
        float blown = smoothstep(0.42, 0.80, dot(n, vec3(-0.75, -0.55, 0.45)) + 0.55 * (block(p * 1.3).g - 0.4));
        s.base = mix(s.base, vec3(0.84, 0.87, 0.93), max(blown, smoothstep(0.35, 0.6, n.z)));
    }
    return s;
}

vec3 lamps(vec3 p, vec3 n) {
    if (uLayer == 0) return vec3(0.0);
    vec3 way = normalize(SUN + any_way() * 0.022);
    float faces_ = max(dot(n, way), 0.0);
    return faces_ > 0.0 ? vec3(3.3, 2.65, 2.0) * faces_ * clear(p, p + way * 42.0) : vec3(0.0);
}

vec3 beyond(vec3 dir) {
    if (uLayer == 1) return vec3(0.0);
    float toward = max(dot(dir, SUN), 0.0);
    return mix(vec3(0.34, 0.45, 0.68), vec3(0.20, 0.34, 0.66), clamp(dir.z * 1.3, 0.0, 1.0)) * 1.7 + vec3(0.30, 0.22, 0.17) * pow(toward, 8.0);
}

float mark(float what, vec3 p) {
    return 0.0;
}
