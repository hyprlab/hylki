// The air over the lagoon: the sun nearly down, and streaks of cloud lit
// from beneath.
const vec3 SUNLIGHT = vec3(3.9, 2.05, 0.95);
const vec3 SKYLIGHT = vec3(0.62, 0.45, 0.62);

// How finely the clouds are marched: the steps through them, and those from
// each on toward the sun, every one so much longer than the last.
const int STEPS = 90, LOOKS = 4;
const float STRIDE = 2.5;

const float BASE = 1500.0, TOP = 2150.0;
const float WIDE = 8200.0;
const vec2 WIND = vec2(6.0, 1.5);
const float CLEAR = 60000.0;
const float THICK = 0.011;
const vec3 CLOUDLIGHT = vec3(3.7, 1.20, 0.52);
const vec3 SHADE_LOW = vec3(0.52, 0.20, 0.31), SHADE_HIGH = vec3(0.36, 0.22, 0.46);
const float FOLDS = 0.0;                   // how dark it is between their heaps
const float COVER = 0.535;
const float PARTED = 0.85;                 // how far they part before the sun
const vec3 BEAM = vec3(1.0, 0.46, 0.18) * 0.55;
const float HAZE = 0.30;
const vec3 BILLOW = vec3(3400.0, 1700.0, 1300.0);
const float FRAY = 780.0, TORN = 0.62;

vec3 sky(vec3 dir) {
    float up = max(dir.z, 0.0);
    float toward = max(dot(dir, uSun), 0.0);
    float west = 0.35 + 0.65 * pow(toward, 3.0);
    vec3 c = mix(vec3(0.115, 0.125, 0.40), vec3(0.42, 0.19, 0.42), exp(-up * 3.4));
    c = mix(c, vec3(0.98, 0.33, 0.31), exp(-up * 8.5) * (0.45 + 0.55 * west));
    c = mix(c, vec3(1.80, 0.50, 0.09), exp(-up * 15.0) * west);
    c += vec3(1.0, 0.43, 0.13) * (0.34 * pow(toward, 14.0) + 1.1 * pow(toward, 110.0) + 2.2 * pow(toward, 1500.0));
    return c;
}

vec3 disc(vec3 dir) {
    return vec3(40.0, 27.0, 13.0) * smoothstep(0.99987, 0.99992, dot(dir, uSun));
}

float body(float high, float cover) {
    return smoothstep(0.0, 0.14, high) * (1.0 - smoothstep(0.20 + 0.40 * cover, 0.45 + 0.55 * cover, high));
}
