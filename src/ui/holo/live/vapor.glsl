// The sky and the net of light on the floor, which are also mirrored.
uniform float uPixel;    // how wide a point of the picture is, in radians
uniform float uRingOn;   // the ring breathes

const vec3 LOW = vec3(1.0, 0.24, 0.48), MID = vec3(0.36, 0.07, 0.52), HIGH = vec3(0.055, 0.020, 0.19);

// How much of a step of `at` lies on lines `wide` wide at every whole
// number: exactly, however small the lines get, so that they turn into an
// even glow far off and never into dots.
float on_line(float at, float step_, float wide) {
    step_ = max(step_, 1e-5);
    vec2 e = at + vec2(0.5, -0.5) * step_ + 0.5 * wide;
    vec2 sum = floor(e) * wide + min(fract(e), wide);
    return clamp((sum.x - sum.y) / step_, 0.0, 1.0);
}

vec3 star(vec2 q, float many, float size, float px) {
    vec2 cell = floor(q), h = hash2(cell + many);
    vec2 s = abs(fract(q) - 0.2 - 0.6 * h);
    float r = max(size * (0.5 + h.x), px * 0.8), dim = size * size / (r * r) * (0.5 + h.x) * (0.5 + h.x);
    float a = exp(-dot(s, s) / (r * r)) * dim;
    // The bright ones have four points.
    float bright = step(0.86, h.y);
    a += bright * 0.45 * (exp(-s.x / r * 1.3 - s.y * 9.0) + exp(-s.y / r * 1.3 - s.x * 9.0)) * dim;
    vec3 hue = mix(vec3(1.0, 0.75, 0.95), vec3(0.75, 0.95, 1.0), h.x);
    return hue * a * step(many, hash(cell + 9.0)) * (0.65 + 0.35 * sin(uSecs * (0.5 + h.y) + 50.0 * h.x));
}

// Mountains cut out of paper, one range behind the other.
float paper(float a, float many, float seed) {
    float x = a * many, i = floor(x), f = x - i;
    float p = hash(vec2(i, seed)), q = hash(vec2(i + 1.0, seed));
    return mix(p, q, f);
}

vec3 heaven(vec3 dir, float px) {
    float up = max(dir.z, 0.0);
    vec3 c = mix(LOW, MID, smoothstep(0.0, 0.22, up));
    c = mix(c, HIGH, smoothstep(0.12, 0.52, up));
    c += vec3(0.40, 0.16, 0.05) * exp(-up * 16.0);
    vec2 q = vec2(atan(dir.x, dir.y), asin(clamp(dir.z, -1.0, 1.0)));
    float night = smoothstep(0.14, 0.42, up);
    if (night > 0.0) c += (1.9 * star(q * 52.0, 0.86, 0.035, px * 52.0) + 1.1 * star(q * 90.0 + 3.0, 0.80, 0.030, px * 90.0)) * night;
    // The sun, cut into stripes that sink through it.
    float r = acos(clamp(dot(dir, SUN), -1.0, 1.0));
    float down = (dir.z - SUN.z) / DISC;
    float thick = clamp(0.16 - 0.46 * down, 0.0, 0.62);
    float cut = down * 5.2 + 0.060 * uSecs;
    float stripe = 1.0 - on_line(cut + 0.5, px / DISC * 5.2 * 1.3, thick);
    float in_ = smoothstep(DISC + 0.7 * px, DISC - 0.7 * px, r);
    vec3 sun = mix(vec3(1.0, 0.045, 0.42), vec3(1.0, 0.30, 0.16), smoothstep(-0.95, 0.05, down));
    sun = mix(sun, vec3(1.0, 0.80, 0.13), smoothstep(-0.15, 0.95, down));
    float beside = max(r - DISC, 0.0);
    c += vec3(1.0, 0.26, 0.42) * (0.24 * exp(-beside * 9.0) + 0.12 * exp(-beside * 50.0));
    c = mix(c, sun * 1.45, in_ * stripe);
    // Bars of cloud, lit from below, with a hard underside.
    vec2 at = vec2(dir.x / (up + 0.25), up);
    float lump = block(vec3(at.x * 0.16 + 0.0012 * uSecs, at.y * 1.6, 0.3)).b * 0.62 + block(vec3(at.x * 0.55 + 0.0020 * uSecs, at.y * 5.5, 0.6)).b * 0.28 + block(vec3(at.x * 1.7 + 0.0030 * uSecs, at.y * 17.0, 0.9)).b * 0.10;
    float cloud = smoothstep(0.52, 0.66, lump) * smoothstep(0.05, 0.14, up) * smoothstep(0.46, 0.24, up);
    vec3 lit = mix(vec3(0.44, 0.10, 0.50), vec3(1.10, 0.40, 0.56), smoothstep(0.72, 0.54, lump));
    c = mix(c, lit, cloud * mix(0.62, 0.38, in_));
    // The furthest hills.
    float a = q.x;
    float far = 0.020 + 0.060 * paper(a, 13.0, 3.0) + 0.018 * paper(a, 41.0, 5.0), near = 0.008 + 0.050 * paper(a, 17.0, 8.0) + 0.012 * paper(a, 53.0, 2.0);
    c = mix(c, vec3(0.62, 0.13, 0.46) + vec3(0.30, 0.10, 0.02) * exp(-up * 40.0), smoothstep(0.8 * px, -0.8 * px, up - far) * 0.80);
    c = mix(c, vec3(0.40, 0.075, 0.42) + vec3(0.42, 0.12, 0.10) * exp(-up * 40.0), smoothstep(0.8 * px, -0.8 * px, up - near) * 0.85);
    return c;
}

const float CELL = 1.25;

// The net of light on the floor at a place `t` off, seen along `dir`.
vec3 grid(vec2 p, float t, vec3 dir, float px) {
    float run = 0.55 * uSecs;
    vec2 at = vec2(p.x, p.y + run) / CELL;
    // How far a point of the picture reaches on the floor, each way.
    float side_ = t * px / CELL, deep = side_ / max(abs(dir.z), 1e-3);
    vec2 ahead = abs(normalize(dir.xy + 1e-5));
    vec2 step_ = vec2(side_ * ahead.y + deep * ahead.x, side_ * ahead.x + deep * ahead.y) * 1.25;
    vec2 l = vec2(on_line(at.x, step_.x, 0.022), on_line(at.y, step_.y, 0.022));
    float net = 1.0 - (1.0 - l.x) * (1.0 - l.y);
    vec2 d = abs(fract(at + 0.5) - 0.5);
    vec2 glow = mix(exp(-d * 11.0), vec2(0.181), smoothstep(0.15, 0.7, step_));
    float fade = exp(-t / 46.0);
    vec3 hue = mix(vec3(0.16, 0.85, 1.25), vec3(1.35, 0.16, 0.95), smoothstep(2.0, 26.0, t));
    // Pulses run along the lines now and then.
    float lane = floor(at.x + 0.5), late = hash(vec2(lane, 2.0)), beat = fract(uSecs * 0.11 + late);
    float pulse = exp(-abs(p.y - 60.0 * beat) * 0.55) * step(0.62, hash(vec2(lane, floor(uSecs * 0.11 + late))));
    return (hue * (net * 1.7 + 0.085 * (glow.x + glow.y)) + vec3(0.8, 1.2, 1.4) * pulse * on_line(at.x, step_.x + 0.02, 0.05) * 1.6) * fade;
}

// The other way from shown(): the light behind a color.
vec3 unshown(vec3 c) {
    c = pow(clamp(c, 0.0, 0.985), vec3(2.2));
    vec3 a = 2.43 * c - 2.51, b = 0.59 * c - 0.03;
    return (-b - sqrt(max(b * b - 0.56 * a * c, 0.0))) / (2.0 * a);
}

// A color for the screen, with a grain finer than it has steps.
vec4 out_(vec3 light, float a) {
    float grain = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    return vec4(shown(light) + grain / 255.0, a);
}
