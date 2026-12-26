// The surface: waves that go on over a tile of the sea, how it leans, and the
// light they gather below.
const float TILE = 14.0;

uniform float uSecs;

// How the surface leans at a place, from long swell to ripples. Whole waves
// fit the tile, so it has no seam.
vec2 leaning(vec2 p, float many) {
    vec2 sum = vec2(0.0), q = p * TAU / TILE;
    for (float n = 0.0; n < many; n += 1.0) {
        float a = 0.9 + 2.399963 * n, long_ = 2.0 + 1.55 * n;
        vec2 k = floor(vec2(cos(a), sin(a)) * long_ + 0.5);
        float size = length(k);
        if (size < 1.0) continue;
        // The way of the wind has the most of them.
        float high = 0.115 / (1.0 + 0.22 * size) * (0.55 + 0.45 * cos(a - 0.6));
        float quick = sqrt(9.8 * size * TAU / TILE) * 0.55;
        sum += k / size * high * cos(dot(k, q) - quick * uSecs + 1.7 * n * n);
    }
    return sum;
}
