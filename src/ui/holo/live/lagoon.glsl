// What the sand, the reef and the water have in common.
uniform highp sampler2D uBed;
uniform vec3 uField;     // where the table of the bed begins, and how far it goes

// How high the bed lies; far out it only falls.
float bed(vec2 p) {
    vec2 at = (p - uField.xy) / uField.z;
    float z = textureLod(uBed, at, 0.0).r;
    vec2 out_ = max(max(-at, at - 1.0), 0.0) * uField.z;
    return z - 0.02 * max(out_.x, out_.y);
}

// Waves come in one after another, so many seconds apart, and from the last
// before the beach to that it is so many meters.
const float ROUND = 8.5, APART = 13.0;
// Where the sea stands between two of them, and how high the largest run up.
const float REST = -0.035, RUNS = 0.215;
// The part of a round in which one runs up; the rest it takes to draw back.
const float UP = 0.30;

// They do not come in everywhere at once.
float lag(float y) {
    return 0.15 * sin(0.071 * y + 1.3) + 0.055 * sin(0.163 * y) + 0.014 * sin(0.47 * y + 2.0);
}

// How large the wave number `k` is there.
float strength(float k, float y) {
    return clamp(0.52 + 0.38 * hash(vec2(k, 3.7)) + 0.12 * sin(0.21 * y + 2.4 * k) + 0.05 * sin(0.83 * y + 4.1 * k), 0.2, 1.0);
}

// How far one is up the beach by so much of its round.
float reach(float f) {
    return f < UP ? sin(f / UP * TAU * 0.25) : pow(max(cos((f - UP) / (1.0 - UP) * TAU * 0.25), 0.0), 1.3);
}

// Which wave is on the beach, and how much of its round has gone.
vec2 turn_of(float y) {
    float at = uSecs / ROUND + lag(y);
    return vec2(floor(at), fract(at));
}

// How high the water stands at its edge.
float swash(vec2 p) {
    vec2 now = turn_of(p.y);
    return REST + RUNS * strength(now.x, p.y) * reach(now.y);
}

// How long ago water was last on sand that lies `z` high, in rounds.
float since(vec2 p, float z) {
    vec2 now = turn_of(p.y);
    float last = 9.0;
    for (int i = 0; i < 3; i++) {
        float q = (z - REST) / (RUNS * strength(now.x - float(i), p.y));
        if (q >= 1.0) continue;
        q = max(q, 0.0);
        float comes = asin(q) / (TAU * 0.25) * UP, goes = UP + (1.0 - UP) * acos(pow(q, 1.0 / 1.3)) / (TAU * 0.25);
        float gone = now.y + float(i);
        if (gone < comes) continue;
        last = min(last, max(gone - goes, 0.0));
    }
    return last;
}

// The walls of foam's bubbles, 1 on them and 0 within.
float web(vec2 p) {
    vec2 at = floor(p), f = fract(p);
    float one = 9.0, two = 9.0;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 g = vec2(i, j);
        float a = hash(at + g), b = hash(at + g + 31.7);
        float d = length(g + 0.5 + 0.40 * vec2(sin(a * TAU + 0.5 * uSecs), cos(b * TAU + 0.4 * uSecs)) - f);
        if (d < one) { two = one; one = d; } else two = min(two, d);
    }
    return 1.0 - smoothstep(0.0, 0.42, two - one);
}

// Foam that covers so much of the water: whole where it is thick, and lace
// where little is left of it. Also how thick it is there.
vec2 foam_at(vec2 p, float cover, float near) {
    if (cover <= 0.01) return vec2(0.0);
    vec2 q = p + 0.22 * vec2(texture(uBlock, vec3(p / 2.3, 0.02 * uSecs)).a, texture(uBlock, vec3(p / 2.3, 0.5)).a);
    float net = 0.50 * web(q * 2.6) + 0.30 * web(q * 6.1 + 7.0) + 0.38 * texture(uBlock, vec3(q / 1.7, 0.03 * uSecs)).g;
    // Up close it is made of bubbles.
    if (near > 0.0) net += near * 0.30 * (web(p * 17.0) - 0.45);
    float body = clamp((net + cover - 0.98) * 1.15, 0.0, 1.0);
    return vec2(smoothstep(0.0, 0.30, body) * min(cover * 1.8, 1.0), body);
}

// The light on it: white, a little warm, and in its own shade lower down.
vec3 foam_light(float body, float open) {
    return mix(vec3(0.62, 0.53, 0.60), vec3(1.34, 1.16, 1.05), 0.25 + 0.75 * body) * (0.72 + 0.28 * open);
}

vec3 airy(vec3 light, vec3 off, float clear) {
    float far = length(off);
    vec3 dir = off / far;
    vec3 haze = mix(vec3(0.60, 0.30, 0.42), sky(normalize(vec3(dir.xy, 0.05))), 0.12 + 0.88 * pow(max(dot(dir, uSun), 0.0), 9.0)) * 0.80;
    return mix(haze, light, exp(-far / clear));
}
