// What a thing in the pasture is, as blades.rs numbers it, and of which
// colors.
const int BLADE = 0, STRAW = 1, SEED = 2, LEAF = 3, STEM = 4;
const int DAISY = 5, BUTTERCUP = 6, POPPY = 7, CORNFLOWER = 8, CLOVER = 9, PARSLEY = 10, SAGE = 11, BELL = 12, HEART = 13, DARKS = 14;
const int SOIL = 15, RANGE = 16, HILL = 17, WING = 18, BODY = 19;

// What sort of thing a butterfly is to what gathers the light.
const float FLIES = 2.5;

const vec3 DARK[20] = vec3[20](
    vec3(0.026, 0.062, 0.016), vec3(0.120, 0.130, 0.040), vec3(0.150, 0.095, 0.062), vec3(0.022, 0.070, 0.014), vec3(0.052, 0.098, 0.022),
    vec3(0.700, 0.700, 0.660), vec3(0.800, 0.540, 0.006), vec3(0.500, 0.012, 0.004), vec3(0.050, 0.090, 0.460), vec3(0.330, 0.050, 0.170), vec3(0.560, 0.600, 0.470),
    vec3(0.110, 0.050, 0.300), vec3(0.150, 0.130, 0.500), vec3(0.560, 0.270, 0.006), vec3(0.010, 0.008, 0.012),
    vec3(0.030, 0.021, 0.013), vec3(0.090, 0.086, 0.088), vec3(0.060, 0.120, 0.022), vec3(0.500), vec3(0.018, 0.014, 0.012));
const vec3 PALE[20] = vec3[20](
    vec3(0.088, 0.152, 0.036), vec3(0.330, 0.270, 0.125), vec3(0.420, 0.320, 0.190), vec3(0.066, 0.150, 0.026), vec3(0.130, 0.175, 0.052),
    vec3(0.870, 0.870, 0.850), vec3(0.930, 0.760, 0.020), vec3(0.800, 0.046, 0.010), vec3(0.130, 0.230, 0.800), vec3(0.560, 0.190, 0.360), vec3(0.830, 0.840, 0.760),
    vec3(0.300, 0.150, 0.640), vec3(0.330, 0.290, 0.760), vec3(0.800, 0.500, 0.020), vec3(0.075, 0.048, 0.050),
    vec3(0.115, 0.082, 0.050), vec3(0.300, 0.280, 0.260), vec3(0.150, 0.200, 0.045), vec3(0.700), vec3(0.070, 0.052, 0.040));

// Grass: blue green where it is lush, yellow where it is not, and some of it
// dry.
vec3 grassy(float which, float hue) {
    vec3 c = mix(DARK[BLADE], PALE[BLADE], 0.22 + 0.56 * which);
    return c * mix(vec3(0.70, 0.90, 1.30), vec3(1.40, 1.10, 0.72), hue);
}

const vec3 DEAD = vec3(0.330, 0.255, 0.120);

// What light becomes on its way through a leaf or a petal: it leaves the rest
// of its color there.
vec3 through_leaf(vec3 base, bool green) {
    return green ? base * vec3(1.62, 1.78, 0.52) + vec3(0.010, 0.013, 0.0) : base * mix(vec3(1.0), base / max(max(base.r, max(base.g, base.b)), 0.05), 0.55);
}
