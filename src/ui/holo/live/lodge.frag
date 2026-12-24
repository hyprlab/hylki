// The lodge as it lives: the fire and its light, and the snow outside.
float rising(vec3 p) {
    return block(p).b * 0.62 + block(p * vec3(2.1, 2.1, 1.9) + 0.37).b * 0.38;
}

// The fire along a ray: light, and how much it hides.
vec3 fire(vec3 from, vec3 dir, float most) {
    float in_ = (FRONT + 0.10 - from.y) / dir.y, out_ = min((5.46 - from.y) / dir.y, most);
    vec3 a = from + dir * in_ - HEARTH;
    if (out_ <= in_ || abs(a.x) > 0.75 || a.z < -0.4 || a.z > 0.95) return vec3(0.0);
    const int STEPS = 26;
    float stride = (out_ - in_) / float(STEPS);
    vec3 sum = vec3(0.0);
    float t = in_ + stride * hash(gl_FragCoord.xy + fract(uSecs) * 61.0);
    for (int i = 0; i < STEPS; i++, t += stride) {
        vec3 p = from + dir * t - HEARTH;
        float high = (p.z + 0.10) / 0.92;
        if (high < 0.0 || high > 1.25) continue;
        // Drawn up, and torn as it goes.
        vec3 on = vec3(p.x * 0.62, p.y * 0.62, p.z * 0.30 - 0.36 * uSecs);
        vec2 sway_ = vec2(rising(on + 0.13), rising(on + 0.71)) - 0.5;
        vec2 q = p.xy + sway_ * 0.55 * high;
        // Tongues that come and go along the logs.
        float tongue = 0.50 + 0.62 * block(vec3(q.x * 0.55 + 0.2, uSecs * 0.11, 0.3)).b + 0.16 * sin(q.x * 11.0 + 2.6 * uSecs);
        float body = 1.0 - high / tongue - pow(abs(q.x) / 0.50, 2.6) - pow(abs(q.y) / 0.19, 2.0);
        float torn = rising(vec3(p.x * 1.5, p.y * 1.5, p.z * 0.66 - 0.80 * uSecs));
        float d = clamp(body * 1.25 - 1.15 * (torn - 0.30) * (0.35 + high), 0.0, 1.0);
        if (d <= 0.0) continue;
        vec3 hot = mix(vec3(1.0, 0.13, 0.010), vec3(1.0, 0.42, 0.055), smoothstep(0.0, 0.30, d));
        hot = mix(hot, vec3(1.0, 0.78, 0.30), smoothstep(0.22, 0.75, d));
        sum += hot * d * (1.0 + 2.2 * d) * stride * 15.0 * (1.05 - 0.45 * high);
    }
    return sum;
}

float sparks(vec3 from, vec3 dir) {
    float t = (5.05 - from.y) / dir.y;
    vec2 p = (from + dir * t - HEARTH).xz;
    float sum = 0.0;
    for (int i = 0; i < 9; i++) {
        float n = float(i), life = fract(uSecs * (0.21 + 0.03 * n) + n * 0.37), turn_ = floor(uSecs * (0.21 + 0.03 * n) + n * 0.37);
        vec2 h = hash2(vec2(n, turn_));
        vec2 at = vec2((h.x - 0.5) * 0.5 + 0.10 * sin(6.0 * life + 9.0 * h.y) * life, 0.10 + 0.95 * life);
        sum += smoothstep(0.0075, 0.0, length(p - at)) * smoothstep(0.0, 0.1, life) * (1.0 - life) * step(0.45, h.y);
    }
    return sum;
}

float ridge(float x, float seed, float size) {
    float h = 0.0, part = 1.0;
    for (int i = 0; i < 5; i++) {
        h += part * (1.0 - abs(2.0 * block(vec3(x * size, seed, 0.21 * float(i))).b - 1.0));
        size *= 2.07;
        part *= 0.48;
    }
    return h * 0.52;
}

// What is outside: a clear cold night over the fells, and snow.
vec3 night(vec3 from, vec3 dir) {
    float up = dir.z / dir.y, across = dir.x / dir.y;
    vec3 sky = mix(vec3(0.085, 0.17, 0.36), vec3(0.014, 0.034, 0.105), smoothstep(-0.02, 0.45, up));
    vec2 cell = floor(vec2(across, up) * 74.0);
    vec2 star = hash2(cell);
    float d = length(fract(vec2(across, up) * 74.0) - 0.2 - 0.6 * star);
    sky += vec3(0.8, 0.9, 1.0) * smoothstep(0.10, 0.0, d) * step(0.80, hash(cell + 5.0)) * (0.35 + 0.65 * hash(cell + 9.0)) * (0.75 + 0.25 * sin(uSecs * 1.7 + 40.0 * star.x));
    vec2 moon = vec2(across - 0.66, up - 0.27);
    float r = length(moon);
    sky += vec3(0.75, 0.86, 1.0) * (smoothstep(0.034, 0.031, r) * 1.5 + 0.10 * exp(-r * 9.0));
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        float top = 0.150 - 0.075 * n + (0.150 - 0.035 * n) * (ridge(across + 0.3 * n, 0.17 + 0.31 * n, 0.55 + 0.35 * n) - 0.5);
        float in_ = smoothstep(0.0, 0.0035, top - up);
        float lit = clamp(0.55 + 6.0 * (ridge(across + 0.3 * n + 0.012, 0.17 + 0.31 * n, 0.55 + 0.35 * n) - ridge(across + 0.3 * n - 0.004, 0.17 + 0.31 * n, 0.55 + 0.35 * n)) + 1.1 * (block(vec3(across * 2.3 + up * 1.4, up * 3.6, n * 0.3)).g - 0.45), 0.0, 1.0);
        vec3 snow = mix(vec3(0.030, 0.062, 0.155), vec3(0.23, 0.34, 0.56), lit) * (0.80 + 0.13 * n);
        sky = mix(sky, mix(snow, vec3(0.085, 0.16, 0.33), 0.42 - 0.18 * n), in_);
    }
    // Spruces at the edge of the clearing, bent under what lies on them.
    for (int i = 0; i < 2; i++) {
        float n = float(i), wide = 0.085 + 0.045 * n;
        float k = floor(across / wide), at = fract(across / wide) - 0.5;
        vec2 h = hash2(vec2(k, 3.0 + n));
        float tall = -0.105 - 0.035 * n + (0.115 + 0.055 * n) * (0.45 + 0.75 * h.x), down = tall - up;
        float tiers = fract(down * (64.0 - 14.0 * n) + 0.25 * abs(at));
        float half_ = down * (0.24 + 0.08 * h.y) * (0.70 + 0.45 * tiers) + 0.0012;
        float in_ = smoothstep(0.0, 0.002, half_ - abs(at + 0.2 * (h.y - 0.5)) * wide) * step(0.0, down);
        vec3 tree = mix(vec3(0.010, 0.022, 0.040), vec3(0.20, 0.30, 0.50), smoothstep(0.75, 0.15, tiers) * (0.6 + 0.4 * step(0.0, at)));
        sky = mix(sky, tree * (1.0 - 0.25 * n), in_);
    }
    float ground = smoothstep(0.0, 0.004, -0.165 + 0.012 * block(vec3(across * 0.5, 0.4, 0.4)).b - up);
    sky = mix(sky, vec3(0.13, 0.215, 0.40) * (0.8 + 0.5 * block(vec3(across * 0.8, up * 3.0, 0.1)).b), ground);
    // It snows in several depths at once.
    for (int i = 0; i < 6; i++) {
        float n = float(i), size = 30.0 - 4.2 * n;
        vec2 q = vec2(across + 0.02 * sin(uSecs * 0.5 + n + up * 6.0) + 0.006 * uSecs, up + uSecs * (0.030 + 0.012 * n)) * size + n * 7.3;
        vec2 c = floor(q), h = hash2(c + n * 11.0);
        float flake = smoothstep(0.085, 0.03, length(fract(q) - 0.15 - 0.7 * h)) * step(0.42, hash(c + 3.3));
        sky += vec3(0.42, 0.55, 0.80) * flake * (0.35 + 0.10 * n);
    }
    return sky;
}

void main() {
    vec2 at = on_plate();
    vec3 dir = normalize(vDir);
    vec4 lamps = texture(uPlateA, at), left = texture(uPlateB, at), right = texture(uPlateC, at);
    // It flares and sinks, never twice the same.
    float a = block(vec3(uSecs * 0.115, 0.3, 0.7)).b, b = block(vec3(uSecs * 0.131, 0.8, 0.2)).b, c = block(vec3(uSecs * 0.46, 0.1, 0.4)).b;
    float one = 0.66 + 0.62 * a + 0.22 * (c - 0.5), two = 0.66 + 0.62 * b - 0.18 * (c - 0.5);
    vec3 light = lamps.rgb * (0.97 + 0.06 * block(vec3(uSecs * 0.2, 0.5, 0.5)).b) + left.rgb * one + right.rgb * two;
    if (left.a > 0.002) {
        float t = (PANE.y - uEye.y) / dir.y;
        vec2 on = (uEye + dir * t - PANE).xz / PANE_HALF;
        vec3 out_ = night(uEye, dir) * 0.85;
        // Frost has crept in from the corners.
        vec2 pane = vec2(abs(on.x) * 2.0 - 1.0, on.y > 0.29 ? (on.y - 0.645) / 0.355 : (on.y + 0.355) / 0.645);
        float edge = pow(max(abs(pane.x), abs(pane.y)), 5.0) * 0.6 + 0.5 * pow(length(pane) * 0.71, 7.0);
        float frost = clamp(edge * (0.35 + 1.5 * block(vec3(on * 1.9, 0.3)).g) - 0.10, 0.0, 0.75) * smoothstep(1.2, -1.0, on.y);
        out_ = mix(out_, vec3(0.20, 0.27, 0.42) + vec3(0.10, 0.045, 0.012) * one, frost);
        // The room, faint in the glass.
        out_ += vec3(0.055, 0.022, 0.005) * one * exp(-3.0 * length(on - vec2(-0.5, -0.5)));
        light += out_ * left.a;
    }
    light += fire(uEye, dir, lamps.a) * (0.75 + 0.25 * (one + two));
    light += vec3(9.0, 3.0, 0.5) * sparks(uEye, dir);
    // The air before the fire is full of its light.
    vec3 near = HEARTH + vec3(0.0, 0.0, 0.25) - uEye;
    float off = length(cross(dir, near)) / length(near);
    light += vec3(0.066, 0.024, 0.006) * (one + two) * (exp(-off * 7.0) + 0.45 * exp(-off * 2.6));
    oColor = vec4(shown(light), 1.0);
}
