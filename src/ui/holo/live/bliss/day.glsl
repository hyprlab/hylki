// The air over the meadow: a clear morning with heaps of white cloud.
const vec3 SUNLIGHT = vec3(4.6, 4.05, 3.1);
const vec3 SKYLIGHT = vec3(0.50, 0.72, 1.10);

// How finely the clouds are marched: the steps through them, and those from
// each on toward the sun, every one so much longer than the last.
const int STEPS = 90, LOOKS = 6;
const float STRIDE = 1.7;

const float BASE = 1150.0, TOP = 1980.0;   // of the clouds, meters
const float WIDE = 5600.0;                 // of the pattern they come in
const vec2 WIND = vec2(9.0, 2.5);          // meters a second
const float CLEAR = 26000.0;                // how far off they are seen
const float THICK = 0.021;
const vec3 CLOUDLIGHT = vec3(2.5, 2.33, 2.1);
const vec3 SHADE_LOW = vec3(0.46, 0.56, 0.74), SHADE_HIGH = vec3(0.80, 0.98, 1.30);
const float FOLDS = 0.0;                   // how dark it is between their heaps
const float COVER = 0.58;
const float PARTED = 0.30;                 // how far they part before the sun
const vec3 BEAM = vec3(0.94, 0.95, 0.90);
const float HAZE = 0.09;                  // how much of it far from the sun, which grays the blue
const vec3 BILLOW = vec3(1500.0, 1500.0, 1300.0);
const float FRAY = 610.0, TORN = 0.52;

vec3 sky(vec3 dir) {
    float up = max(dir.z, 0.0);
    vec3 c = mix(vec3(0.20, 0.50, 1.05), vec3(0.004, 0.085, 0.62), 1.0 - exp(-up * 6.5));
    float toward = max(dot(dir, uSun), 0.0);
    c += vec3(1.0, 0.92, 0.76) * (0.03 * pow(toward, 16.0) + 0.30 * pow(toward, 90.0) + 1.6 * pow(toward, 900.0));
    return c;
}

vec3 disc(vec3 dir) {
    return vec3(30.0, 27.0, 22.0) * smoothstep(0.99987, 0.99992, dot(dir, uSun));
}

float body(float high, float cover) {
    return smoothstep(0.0, 0.07, high) * (1.0 - smoothstep(0.10 + 0.45 * cover, 0.35 + 0.65 * cover, high));
}
