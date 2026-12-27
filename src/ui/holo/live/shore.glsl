// What the sand, the reef and the water have in common: the bed, and the waves
// that run up it.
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
