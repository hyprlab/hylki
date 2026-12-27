// The waves, from the swell down to what the wind draws on it. The tiles are
// so many meters large, and the last fits on the one before.
uniform highp sampler2D uWaves0;
uniform highp sampler2D uWaves1;
uniform highp sampler2D uWaves2;
const vec3 TILES = vec3(33.0, 6.5, 1.3);

// How high the open water stands there: only its larger waves lift it.
float heaves(vec2 p, float deep) {
    return textureLod(uWaves0, p / TILES.x, 1.0).x * TILES.x * clamp(deep / 1.6, 0.0, 1.0);
}

// How large a wave is so far off the shore: it rises as the bottom does, and
// falls over just before the sand.
float grows(float o) {
    return 0.030 + 0.245 * smoothstep(20.0, 4.2, o) * smoothstep(-0.6, 3.4, o);
}

// Where the one next there is: before 0 its steep front, after it its back.
vec2 wave_at(float o, float y) {
    // They do not come in as straight lines, and lean over as they slow down.
    float at = uSecs / ROUND + o / APART + lag(y) + 0.020 * sin(0.9 * y + 0.5 * o) + 0.011 * sin(2.3 * y - 0.8 * o + 1.0) + 0.006 * sin(5.1 * y + 1.7);
    float k = floor(at + 0.5);
    return vec2(k, at - k);
}

float surge(float o, float y) {
    vec2 w = wave_at(o, y);
    // The nearer, the steeper it stands in front.
    float near = smoothstep(14.0, 3.5, o), r = w.y / (w.y < 0.0 ? mix(0.085, 0.026, near) : mix(0.120, 0.100, near));
    // No crest is as high all along.
    float uneven = 0.80 + 0.20 * sin(0.63 * y + 2.0 * w.x) + 0.12 * sin(1.9 * y + 5.0 * w.x);
    return grows(o) * strength(w.x, y) * uneven * exp(-r * r);
}
