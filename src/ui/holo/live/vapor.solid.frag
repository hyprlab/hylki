// Marble, gold, chrome, glass and glaze, and palms the color of a pool.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vOwn;
in float vWhich;
in vec2 vTurn;
uniform highp sampler2D uShade;
uniform highp sampler2D uAround;     // four views from the middle of it all
uniform float uProbe;    // 1 for what the chrome is to mirror
uniform float uViews;    // 0 when there are no such views

float kept(vec2 at) {
    vec2 h = textureLod(uShade, at, 0.0).rg;
    return (h.r * 65280.0 + h.g * 255.0) / 65535.0;
}

// How much of the key light gets here.
float lit(vec3 p, vec3 n) {
    vec3 s = from_key(p + n * 0.022);
    if (max(max(abs(s.x - 0.5), abs(s.y - 0.5)), abs(s.z - 0.5)) > 0.495) return 1.0;
    float sum = 0.0;
    for (int i = 0; i < 16; i++) {
        float a = float(i) * 2.39996, r = 0.030 * sqrt((float(i) + 0.5) / 16.0);
        float d = (kept(s.xy + r * vec2(cos(a), sin(a)) / LIT.w * 0.5) - s.z) * LIT.w * 2.0;
        sum += smoothstep(-0.040, -0.004, d);
    }
    return sum / 16.0;
}

// What is seen from `p` that way, the blurrier the rougher.
vec3 mirrored(vec3 p, vec3 dir, float rough) {
    float px = 0.004 + rough * 0.25;
    vec3 up = vec3(dir.xy, abs(dir.z));
    vec3 c = heaven(up, px);
    float open = 1.0;
    if (dir.z < 0.0) c = c * (0.20 + 0.55 * pow(1.0 + dir.z, 6.0)) + vec3(0.022, 0.006, 0.045);
    if (uViews > 0.5) {
        bool deep = abs(dir.y) > abs(dir.x);
        float k = deep ? (dir.y > 0.0 ? 0.0 : 2.0) : (dir.x > 0.0 ? 1.0 : 3.0);
        vec2 ahead = deep ? vec2(0.0, sign(dir.y)) : vec2(sign(dir.x), 0.0);
        float far = dot(dir.xy, ahead);
        vec2 at = vec2(dot(dir.xy, vec2(ahead.y, -ahead.x)), dir.z) / far;
        float lod = clamp(log2(1.0 + rough * 250.0), 0.0, 5.0), rim = exp2(lod) / float(textureSize(uAround, 0).y / 2);
        vec4 seen = textureLod(uAround, vec2((k + clamp(0.5 + 0.5 * at.x, rim, 1.0 - rim)) / 4.0, (clamp(0.5 + 0.5 * at.y, rim, 1.0 - rim) + (p.x > 0.0 ? 1.0 : 0.0)) / 2.0), lod);
        float in_ = smoothstep(0.98, 0.80, abs(at.y));
        c = mix(c, unshown(seen.rgb), in_);
        open = mix(1.0, seen.a, in_);
    }
    if (dir.z < -0.01 && p.z > 0.0) {
        float t = p.z / -dir.z;
        c += grid(p.xy + dir.xy * t, t + 3.0, dir, px * 1.2) * open;
    }
    return c;
}

float vein(vec3 p) {
    // Two sheets that were folded, as real veins are, and come and go.
    vec3 q = p + 0.75 * (block(p * 0.31).rgb - 0.5) + 0.22 * (block(p * 1.1).rgb - 0.5);
    float a = abs(fract(dot(q, vec3(0.55, 0.30, 0.78)) * 0.95) - 0.5), b = abs(fract(dot(q, vec3(-0.62, 0.41, 0.55)) * 1.7 + 0.3) - 0.5);
    vec2 some = smoothstep(0.35, 0.65, vec2(block(p * 0.47 + 0.2).b, block(p * 0.61 + 0.7).b));
    return smoothstep(0.030, 0.0, a) * 0.70 * some.x + smoothstep(0.10, 0.0, a) * 0.16 + smoothstep(0.020, 0.0, b) * 0.45 * some.y;
}

// Squares of two colors, as much of each as a point of the picture has.
float checks(vec2 p) {
    vec2 w = max(fwidth(p), 1e-4);
    vec2 i = 2.0 * (abs(fract((p - 0.5 * w) * 0.5) - 0.5) - abs(fract((p + 0.5 * w) * 0.5) - 0.5)) / w;
    return 0.5 - 0.5 * i.x * i.y;
}

float beside(vec2 p, vec2 a, vec2 b) {
    vec2 q = p - a, d = b - a;
    return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0));
}

// The key that runs round a temple.
float key(vec2 p) {
    vec2 q = vec2(fract(p.x), p.y);
    float d = min(beside(q, vec2(0.0, 0.18), vec2(0.0, 0.82)), beside(q, vec2(1.0, 0.18), vec2(1.0, 0.82)));
    d = min(d, beside(q, vec2(0.0, 0.82), vec2(0.76, 0.82)));
    d = min(d, beside(q, vec2(0.76, 0.82), vec2(0.76, 0.38)));
    d = min(d, beside(q, vec2(0.76, 0.38), vec2(0.50, 0.38)));
    d = min(d, beside(q, vec2(0.50, 0.38), vec2(0.50, 0.60)));
    d = min(d, beside(q, vec2(0.50, 0.60), vec2(0.25, 0.60)));
    d = min(d, beside(q, vec2(0.25, 0.60), vec2(0.25, 0.18)));
    d = min(d, beside(q, vec2(0.25, 0.18), vec2(1.0, 0.18)));
    float w = max(fwidth(p.x), fwidth(p.y));
    return smoothstep(0.065 + 0.7 * w, 0.065 - 0.7 * w, d);
}

void main() {
    int kind = int(vTint.x + 0.002);
    float more = fract(vTint.x + 0.002), open = vTint.w;
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far, n = normalize(vFaces);
    if (kind == NEON) {
        oColor = out_(vec3(0.30, 1.70, 1.95) * uRingOn, 0.0);
        return;
    }
    if (kind == CHROME && uProbe > 0.5) discard;
    bool leaf = kind == PALM;
    if (leaf && dot(n, dir) > 0.0) n = -n;
    if (leaf || kind == STALK || kind == BARK || kind == NUT || kind == DRIFT) open = 1.0;
    float sees = max(-dot(n, dir), kind == CHROME ? 0.0 : 0.10), rim = pow(1.0 - sees, 5.0);
    vec3 back = reflect(dir, n);

    vec3 base = vec3(0.80);
    float gloss = 0.04, rough = 0.10, soft = 0.0;
    vec3 tone = vec3(1.0), glow = vec3(0.0);
    if (kind == MARBLE) {
        // The bust is of a whiter stone, with fewer veins.
        float v = vein(more > 0.2 && more < 0.5 ? vAt * 1.6 : vOwn * 1.15 + vWhich * 3.7) * (more > 0.2 && more < 0.5 ? 0.30 : 1.0);
        base = mix(vec3(0.86, 0.82, 0.86), vec3(0.36, 0.30, 0.44), v) * (0.93 + 0.14 * block(vAt * 0.9).g);
        if (more > 0.55) base *= 0.80 + 0.35 * block(vAt * 2.6).g;
        soft = 0.05;
        gloss = more > 0.55 ? 0.01 : 0.045;
    } else if (kind == TILE) {
        vec3 a = abs(vFaces);
        vec2 p = a.z > 0.5 ? vOwn.xy : a.x > a.y ? vOwn.yz : vOwn.xz;
        float dark = checks(p / 0.32 + (a.z > 0.5 ? 0.0 : 0.01));
        base = mix(vec3(0.82, 0.80, 0.88), vec3(0.035, 0.020, 0.075), dark);
        gloss = 0.09; rough = 0.05;
    } else if (kind == KEYS) {
        float k = key(vTint.yz * vec2(1.0, 1.0));
        base = mix(vec3(0.060, 0.022, 0.13), vec3(0.86, 0.80, 0.84), k);
        gloss = 0.05;
    } else if (kind == GOLD) {
        base = vec3(0.60, 0.36, 0.055);
        tone = vec3(1.0, 0.80, 0.34); gloss = 0.55; rough = 0.16;
    } else if (kind == CHROME) {
        base = vec3(0.0); gloss = 0.88; rough = clamp(length(fwidth(back)) * 0.8 - 0.008, 0.0, 0.5); tone = vec3(0.96, 0.97, 1.0);
    } else if (kind == GLOSS) {
        // Glazes that run from one color into another.
        base = more > 0.5 ? mix(vec3(0.95, 0.72, 0.10), vec3(0.98, 0.20, 0.42), smoothstep(0.1, 0.9, vTint.y))
                          : mix(vec3(0.98, 0.26, 0.55), vec3(0.16, 0.72, 0.80), 0.5 + 0.5 * n.z);
        gloss = 0.05; rough = 0.02; soft = 0.15;
    } else if (kind == GEM) {
        // Light goes in, breaks and comes out in colors.
        float edge = min(vTint.y, min(vTint.z, vTint.w)), w = fwidth(edge);
        vec3 c;
        mat2 round_ = mat2(vTurn, vec2(-vTurn.y, vTurn.x));
        vec3 bent = refract(dir, n, 0.60);
        // Where it meets the far side, and how that is cut.
        vec3 q = vOwn, to = vec3(bent.xy * round_, bent.z);
        float ahead = dot(q.xy, to.xy), side_ = dot(to.xy, to.xy);
        q += to * max(-ahead + sqrt(max(ahead * ahead + side_ * (0.30 - dot(q.xy, q.xy)), 0.0)), 0.0) / side_;
        bool low = q.z < 0.0;
        float a = (floor(atan(q.y, q.x) / TAU * 7.0 + (low ? 0.0 : 0.5)) + (low ? 0.5 : 0.0)) / 7.0 * TAU;
        vec3 wall = normalize(vec3(cos(a), sin(a), low ? -0.42 : 0.38));
        wall.xy = round_ * wall.xy;
        vec3 in_ = reflect(bent, -wall);
        c.r = mirrored(vAt, normalize(in_ + 0.09 * n), 0.03).r;
        c.g = mirrored(vAt, in_, 0.03).g;
        c.b = mirrored(vAt, normalize(in_ - 0.09 * n), 0.03).b;
        vec3 film = mix(vec3(0.01, 0.13, 0.20), vec3(0.20, 0.03, 0.17), 0.5 + 0.5 * cos(TAU * (1.1 * sees + 0.9 * more)));
        c = c * c * vec3(0.80, 1.15, 1.25) * 1.3 + c * 0.18 + film;
        c = mix(c, mirrored(vAt, back, 0.0), 0.10 + 0.75 * rim);
        c += vec3(0.75, 0.95, 1.1) * smoothstep(0.009 + w, 0.005 - w * 0.5, edge) * 0.45;
        oColor = out_(c, 0.0);
        return;
    } else if (leaf) {
        float v = abs(vTint.y), own = fract(vTint.z * 7.3 + vWhich);
        base = mix(vec3(0.012, 0.115, 0.130), vec3(0.035, 0.330, 0.270), clamp(own * 0.7 + 0.5 * vTint.w - 0.1, 0.0, 1.0));
        base = mix(base, vec3(0.25, 0.62, 0.50), smoothstep(0.12 + fwidth(v), 0.02, v) * 0.35);
        if (vTint.z > 0.99) base = vec3(0.13, 0.07, 0.15);
        gloss = 0.06; rough = 0.22;
    } else if (kind == STALK) {
        base = vec3(0.10, 0.30, 0.26);
    } else {
        // The bark, ringed by the leaves that fell from it.
        base = vec3(0.30, 0.13, 0.20) * (0.62 + 0.75 * block(vec3(vAt.xy * 1.7, vAt.z * 0.55)).g);
        if (kind == BARK) base *= 0.75 + 0.35 * sin(vTint.w * 116.0);
        gloss = 0.02; rough = 0.3;
    }

    // Three lamps and the sky: warm from the left, the ring from behind, and
    // the sun low over the sea.
    float faces_ = dot(n, KEY);
    float key_ = max((faces_ + soft) / (1.0 + soft), 0.0);
    if (key_ > 0.0) key_ *= lit(vAt, vFaces);
    vec3 light = vec3(1.34, 0.84, 0.80) * key_ * mix(0.65, 1.0, open);
    vec3 sky = mix(vec3(0.42, 0.055, 0.36) * (0.45 + 0.55 * exp(-vAt.z * 0.45)), vec3(0.22, 0.13, 0.50), 0.5 + 0.5 * n.z);
    light += sky * 0.80 * open * open;
    light += vec3(1.45, 0.42, 0.32) * max(dot(n, SUN), 0.0) * mix(0.4, 1.0, open);
    // The nearest of the ring lights the most.
    vec3 to = vAt - RING;
    vec3 near = RING + vec3(normalize(to.xz + 1e-4) * ROUND, 0.0).xzy - vAt;
    vec3 whole = RING - vAt;
    float close = dot(near, near), away = dot(whole, whole);
    light += vec3(0.16, 1.05, 1.25) * uRingOn * open * (1.1 * max(dot(n, near) / sqrt(close) + 0.15, 0.0) / (close + 0.6) + 14.0 * max(dot(n, whole) / sqrt(away) + 0.10, 0.0) / (away + 6.0));
    if (leaf) {
        // They let the evening through.
        light = light * 0.75 + vec3(1.9, 0.60, 0.62) * max(-dot(n, SUN), 0.0) * 0.55 + vec3(0.5, 0.16, 0.30) * pow(max(dot(dir, SUN), 0.0), 6.0);
    }
    vec3 c = base * light;
    float shine = gloss + (1.0 - gloss) * rim * (kind == CHROME ? 0.6 : 0.30) * (1.0 - rough);
    if (kind != BARK && kind != STALK && kind != DRIFT) c += mirrored(vAt, back, rough) * tone * shine * mix(0.35, 1.0, open);
    vec3 h = normalize(KEY - dir);
    if (kind == MARBLE || kind == GLOSS || kind == GOLD || kind == TILE) c += vec3(1.5, 1.1, 1.05) * tone * pow(max(dot(n, h), 0.0), kind == GLOSS ? 260.0 : 60.0) * key_ * (kind == GLOSS ? 2.2 : kind == GOLD ? 0.9 : 0.16);
    // Warm light goes a little way into the stone.
    if (kind == MARBLE) c += vec3(0.16, 0.030, 0.055) * smoothstep(-0.30, 0.10, faces_) * smoothstep(0.55, 0.05, faces_) * open;
    c = mix(c, mix(LOW, MID, 0.35) * 0.85, 1.0 - exp(-far * far / 9000.0));
    oColor = out_(c, 0.0);
}
