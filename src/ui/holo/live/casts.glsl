// The shadows birds throw, on the ground and on each other. Each bird has a
// square of its own on uCasts, drawn anew for every picture as the sun sees
// it at that moment, and nothing of the pictures before is mixed in: what
// moves this fast would drag its shadow behind it.
uniform highp sampler2D uCasts;
uniform vec4 uBirds[8];  // the middle of each, and how far its square goes, 0 for none
uniform int uTile;       // the points of a square, a side

// Across and up, as the sun sees it.
const vec3 CAST_X = normalize(cross(SUN, vec3(0.0, 0.0, 1.0))), CAST_Y = cross(CAST_X, SUN);
// How far a square goes, in lengths of a trunk, as casts.rs has it, and what
// of that the body is as wide as.
const float CAST_WIDE = 2.6;
const float BULK = 0.42 / CAST_WIDE;

// How much of the sun the birds leave to a place. A shadow is softer the
// farther off its bird is, and never harder than `least`; `turn` turns the
// looks about the place, or the edge of each would show.
float past_birds(vec3 p, float least, float turn) {
    float sun = 1.0;
    for (int i = 0; i < 8; i++) {
        vec4 b = uBirds[i];
        vec3 to = p - b.xyz;
        float down = -dot(to, SUN), wide = least + 0.0075 * max(down, 0.0);
        vec2 q = vec2(dot(to, CAST_X), dot(to, CAST_Y));
        if (b.w <= 0.0 || down < -b.w || max(abs(q.x), abs(q.y)) > b.w + wide) continue;
        ivec2 tile = ivec2(i % 4, i / 4) * uTile;
        float own = 0.5 + 0.5 * (down - 0.012) / b.w, met = 0.0;
        for (int k = 0; k < 16; k++) {
            float a = turn + 2.39996 * float(k), r = wide * sqrt((float(k) + 0.5) / 16.0);
            vec2 at = (q + r * vec2(cos(a), sin(a))) / b.w * 0.5 + 0.5;
            if (any(lessThan(at, vec2(0.0))) || any(greaterThanEqual(at, vec2(1.0)))) continue;
            float is = texelFetch(uCasts, tile + ivec2(at * float(uTile)), 0).r;
            met += is < 1.0 && is < own ? 1.0 : 0.0;
        }
        sun *= 1.0 - met / 16.0;
    }
    return sun;
}

// And how much of the light from all around, on what faces `n`.
float beside_birds(vec3 p, vec3 n) {
    float open = 1.0;
    for (int i = 0; i < 8; i++) {
        vec3 to = uBirds[i].xyz - p;
        float r = BULK * uBirds[i].w, l = max(length(to), 1e-3);
        open *= 1.0 - 0.75 * clamp(dot(n, to / l), 0.0, 1.0) * min(r * r / (l * l), 1.0);
    }
    return open;
}
