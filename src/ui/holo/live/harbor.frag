// Walls and what shines on them: lit windows, and lights put up to be seen
// from across the water.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // what wall, how far along it, half its width, how high it goes

vec3 hues(float t) {
    // Around the lights a city likes: rose, violet, blue, sea green, gold.
    const vec3 ROW[6] = vec3[6](vec3(1.10, 0.10, 0.34), vec3(0.74, 0.14, 1.05), vec3(0.16, 0.24, 1.20), vec3(0.08, 0.66, 1.10), vec3(0.10, 0.86, 0.62), vec3(1.15, 0.56, 0.12));
    float at = fract(t) * 6.0;
    int n = int(at);
    return mix(ROW[n % 6], ROW[(n + 1) % 6], smoothstep(0.25, 0.75, fract(at)));
}

// Windows on a grid of `size`; `some` of them are lit.
vec4 windows(vec2 at, vec2 size, float own, float some, float cool) {
    vec2 q = at / size, wide = fwidth(q);
    vec2 cell = floor(q), f = fract(q);
    float h = hash(cell + own * 91.0);
    // Now and then somebody goes to bed.
    float now = hash(cell + own * 37.0 + floor(uSecs / 45.0 + h));
    float row = hash(vec2(cell.y, own * 61.0));
    // Whole floors are lit, or a few rooms of one.
    float floor_ = step(0.80, row) * cool;
    float lit = max(step(1.0 - some * (0.30 + 1.0 * row), now) * (0.18 + 0.82 * pow(hash(cell + 7.7), 1.6)), floor_ * 0.62);
    vec2 in_ = smoothstep(vec2(0.10, 0.20) - wide, vec2(0.10, 0.20) + wide, f) * smoothstep(vec2(0.90, 0.84) + wide, vec2(0.90, 0.84) - wide, f);
    float shape = in_.x * in_.y;
    vec3 c = mix(vec3(1.0, 0.60, 0.26), vec3(0.70, 0.86, 1.0), step(hash(cell + 19.0), cool));
    c = mix(c, vec3(1.0, 0.82, 0.55), 0.35);
    // Too small to be told apart they are all one glow.
    float fine = smoothstep(0.45, 1.3, max(wide.x, wide.y));
    return vec4(mix(c * lit * shape, vec3(0.95, 0.74, 0.50) * some * 0.30, fine), shape * (1.0 - fine));
}

float line(float d, float wide) {
    float pixel = fwidth(d);
    return smoothstep(wide + pixel, wide - pixel * 0.5, abs(d)) * clamp(wide / pixel * 1.4, 0.35, 1.0);
}

void main() {
    float kind = floor(vTint.x), own = (fract(vTint.x) - 0.02) / 0.96;
    float u = vTint.y, z = vAt.z, edge = vTint.z - abs(u), top = vTint.w, part = z / max(top, 1.0);
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far, n = normalize(vFaces);
    // What light there is without its own.
    vec3 street = vec3(0.105, 0.060, 0.045) * exp(-max(z, 0.0) / 45.0) + vec3(0.026, 0.020, 0.048);
    float graze = pow(1.0 - abs(dot(n, dir)), 4.0);
    vec3 c = vec3(0.0);
    if (kind < 7.0) {
        bool flats = kind < 0.5;
        vec3 wall = flats ? mix(vec3(0.42, 0.36, 0.33), vec3(0.32, 0.36, 0.42), own) : vec3(0.10, 0.13, 0.19);
        c = wall * street + (flats ? 0.0 : 1.0) * (0.10 + 0.9 * graze) * night(vec3(n.xy, 0.12)) * 0.55;
        vec2 size = flats ? vec2(2.3, 2.9) : vec2(1.55, 3.5);
        float some = kind == 0.0 ? 0.42 : kind == 1.0 ? 0.52 : kind == 4.0 ? 0.40 : kind == 6.0 ? 0.34 : 0.16;
        vec4 w = windows(vec2(u + 400.0, z), size, own, some, flats ? 0.22 : 0.60);
        c = c * (1.0 - 0.5 * w.a) + w.rgb * (flats ? 0.74 : 0.80) * (0.70 + 0.5 * exp(-z / 120.0));
        vec3 hue = hues(own * 3.7 + 0.012 * uSecs);
        if (kind == 2.0) {
            // Light that falls down the front in threads.
            float lane = u + 60.0 * n.x, thread = floor(lane / 2.4);
            float fall = fract(z / 150.0 + uSecs * 0.050 + 0.35 * sin(thread * 0.42 + own * 6.0));
            float bright = pow(fall, 3.0) * 1.4 + 0.10;
            vec3 h = hues(own * 2.0 + 0.0011 * z + 0.02 * uSecs + 0.05 * sin(thread * 0.3));
            c += h * bright * line(mod(lane, 2.4) - 1.2, 0.42) * 1.5;
        } else if (kind == 3.0) {
            // Bracing, and it is drawn one stretch after the other.
            float bay = vTint.z * 2.0, q = z / bay;
            float a = abs(fract(q) - 0.5) * 2.0 * bay * 0.5, d = min(abs(abs(u) - a), abs(abs(u) - (vTint.z - a)));
            float run = 0.55 + 0.75 * smoothstep(0.30, 0.0, abs(fract(part - uSecs * 0.07) - 0.5));
            c += vec3(0.78, 0.92, 1.0) * (line(d, 0.62) + line(edge, 0.7) + 0.6 * line(mod(z, bay), 0.4)) * run * 1.25;
        } else if (kind == 4.0) {
            float beat = 0.72 + 0.28 * sin(uSecs * 0.6 + own * 20.0 - part * 5.0);
            c += hue * (line(edge, 0.85) * 1.9 + 0.32 * exp(-edge * 0.32)) * beat;
            c += hue * smoothstep(0.84, 1.0, part) * 0.42 * beat;
            c += hue * line(mod(z, 33.0), 0.45) * 0.75 * beat;
        } else if (kind == 5.0) {
            // A screen as large as the house: slow shapes of color.
            vec2 q = vec2(u, z) / 30.0;
            float a = sin(q.x * 1.6 + 0.35 * uSecs + own * 9.0) + sin(q.y * 1.3 - 0.27 * uSecs) + sin((q.x + q.y) * 1.1 + 0.19 * uSecs);
            float ring = 0.5 + 0.5 * sin(5.0 * length(q - vec2(0.7 * sin(0.13 * uSecs), 2.0 + 1.2 * cos(0.11 * uSecs))) - 0.8 * uSecs);
            vec3 h = hues(own * 2.0 + 0.055 * a + 0.015 * uSecs) * (0.22 + 0.78 * ring * ring);
            vec2 cell = abs(fract(vec2(u, z) / 1.7) - 0.5), wide = fwidth(vec2(u, z) / 1.7);
            float dots = mix(smoothstep(0.42, 0.22, max(cell.x, cell.y)), 0.55, smoothstep(0.3, 0.8, max(wide.x, wide.y)));
            float on = smoothstep(2.0, 3.4, edge) * smoothstep(10.0, 13.0, z) * smoothstep(top - 3.0, top - 6.0, z);
            c = mix(c, h * dots * 1.25, on * step(n.y, 0.4));
        } else if (kind == 6.0) {
            float sweep = 0.45 + 0.75 * smoothstep(0.22, 0.0, abs(fract(0.05 * uSecs + own) * 1.4 - 0.2 - part));
            c += mix(vec3(1.0, 0.93, 0.82), hue, 0.30) * line(edge, 0.55) * sweep * (0.25 + 1.1 * part);
            c += vec3(1.0, 0.82, 0.56) * smoothstep(0.90, 1.0, part) * 0.85;
        }
        // Shops and lobbies.
        c += vec3(1.0, 0.62, 0.30) * exp(-max(z - 5.0, 0.0) / 4.0) * (0.35 + 0.75 * hash(vec2(floor(u / 6.0), own * 9.0))) * 0.70;
    } else if (kind == 7.0) {
        c = vec3(0.10) * street * 2.0;
    } else if (kind == 8.0) {
        // Lamps along the edge, a pool of light under each.
        float at = abs(fract(vAt.x / 13.0) - 0.5) * 13.0;
        c = vec3(0.20, 0.17, 0.15) * (0.25 + exp(-at * 0.5)) * vec3(1.0, 0.72, 0.42) + vec3(2.0, 1.45, 0.85) * exp(-at * 2.2 - abs(z - 4.2) * 1.4);
    } else if (kind == 9.0) {
        // Signs, in strokes that mean nothing.
        vec2 q = vec2(u / 6.8 + 0.5, z / 6.4);
        vec2 cell = floor(q * vec2(1.0, 1.0)), f = fract(q);
        float h = hash(cell + own * 17.0);
        float d = min(abs(f.x - 0.5 - 0.22 * (h - 0.5)), abs(f.y - 0.3 - 0.4 * h));
        d = min(d, abs(length(f - 0.5) - 0.18 - 0.16 * h));
        float in_ = step(max(abs(f.x - 0.5), abs(f.y - 0.5)), 0.38);
        float flick = step(0.04, hash(vec2(floor(uSecs * 7.0), own))) * 0.25 + 0.75;
        vec3 hue = hues(own * 1.0 + 0.1 * step(0.5, h));
        float frame_ = line(edge - 0.25, 0.16);
        c = vec3(0.012, 0.010, 0.022) + hue * (smoothstep(0.075, 0.03, d) * in_ * 2.3 + 0.32 * exp(-d * 9.0) + frame_ * 1.6) * flick;
    } else if (kind == 10.0) {
        float blink = 0.35 + 0.65 * smoothstep(0.2, 0.9, sin(uSecs * 2.2 + own * 30.0));
        c = vec3(0.11, 0.12, 0.16) + vec3(2.6, 0.16, 0.10) * smoothstep(0.94, 0.985, part) * blink;
    } else if (kind == 11.0) {
        // The peak: dark woods, houses along its roads.
        c = vec3(0.012, 0.020, 0.024) * (0.6 + 0.9 * block(vAt / 160.0).g) * (0.7 + 0.5 * n.z);
        vec2 q = vAt.xz / vec2(11.0, 6.0), cell = floor(q);
        float road = smoothstep(0.62, 0.80, block(vec3(vAt.x / 900.0, z / 210.0, 0.3)).a);
        float some = 0.010 + 0.34 * road + 0.16 * exp(-z / 70.0);
        float d = length((fract(q) - 0.5) * vec2(11.0, 6.0));
        c += mix(vec3(1.0, 0.62, 0.28), vec3(0.85, 0.92, 1.0), step(0.8, hash(cell + 3.0))) * step(1.0 - some, hash(cell)) * exp(-d * d * 0.35) * 0.95;
    } else if (kind == 12.0) {
        c = mix(vec3(0.090, 0.050, 0.030), vec3(0.055, 0.115, 0.095), step(0.7, own)) * (0.45 + 0.6 * max(n.z, 0.0)) + vec3(0.40, 0.24, 0.11) * exp(-abs(z - top + 0.35) * 7.0) * 0.8;
    } else if (kind == 13.0) {
        // Red cloth between ribs, lamps on the deck beneath it.
        float rib = abs(fract(vTint.z * 7.0 + 0.5) - 0.5);
        vec3 cloth = vec3(0.78, 0.085, 0.045) * (0.72 + 0.35 * block(vec3(vTint.yz * 0.9, own)).g);
        float light = 0.30 + 1.15 * exp(-vTint.z * 1.9) + 0.25 * max(dot(n, vec3(0.3, -0.8, 0.4)), 0.0);
        c = cloth * light * mix(0.42, 1.0, smoothstep(0.02, 0.09, rib)) * vec3(1.05, 0.85, 0.70);
    } else {
        vec2 q = vec2(u / 1.9, fract((z - 2.4) / 3.1));
        float in_ = smoothstep(0.10, 0.16, fract(q.x)) * smoothstep(0.90, 0.84, fract(q.x)) * smoothstep(0.26, 0.32, q.y) * smoothstep(0.82, 0.76, q.y);
        c = mix(vec3(0.34, 0.33, 0.30) * 0.35, vec3(1.0, 0.76, 0.42) * 1.15, in_);
    }
    oColor = vec4(shown(airy(c, far, z)), 1.0);
}
