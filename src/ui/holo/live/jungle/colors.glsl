// What a thing in the forest is, as leaf.rs numbers it, and of which colors:
// the drawing and the ray tracing go by the same.
const int BARK = 0, ROCK = 1, SOIL = 2, STALK = 3, FUNGUS = 4, MOSS = 5, LITTER = 6, PEBBLE = 7;
const int PETAL = 8, CLAW = 9, EAR = 10, BANANA = 11, SLIT = 12, FERN = 13, SHRUB = 14, PALM = 15, FAN = 16, STRIPED = 17;
const int PAINTED = 18, GINGER = 19, NEST = 20, GRASS = 21, CREEPER = 22, STRAP = 23;

const vec3 DARK[24] = vec3[24](
    vec3(0.030, 0.024, 0.018), vec3(0.034, 0.036, 0.034), vec3(0.030, 0.021, 0.013), vec3(0.045, 0.080, 0.018),
    vec3(0.200, 0.110, 0.050), vec3(0.020, 0.044, 0.006), vec3(0.060, 0.034, 0.016), vec3(0.055, 0.050, 0.042),
    vec3(0.500, 0.400, 0.460), vec3(0.260, 0.010, 0.008), vec3(0.018, 0.066, 0.016), vec3(0.030, 0.085, 0.012),
    vec3(0.010, 0.048, 0.013), vec3(0.022, 0.075, 0.009), vec3(0.016, 0.052, 0.010), vec3(0.020, 0.070, 0.011),
    vec3(0.018, 0.074, 0.013), vec3(0.012, 0.050, 0.017), vec3(0.022, 0.078, 0.017), vec3(0.020, 0.070, 0.010),
    vec3(0.042, 0.115, 0.011), vec3(0.038, 0.082, 0.010), vec3(0.028, 0.088, 0.012), vec3(0.032, 0.075, 0.015));
const vec3 PALE[24] = vec3[24](
    vec3(0.165, 0.135, 0.104), vec3(0.185, 0.182, 0.165), vec3(0.110, 0.076, 0.045), vec3(0.140, 0.185, 0.045),
    vec3(0.700, 0.560, 0.360), vec3(0.112, 0.200, 0.022), vec3(0.300, 0.180, 0.075), vec3(0.260, 0.235, 0.195),
    vec3(0.760, 0.680, 0.720), vec3(0.560, 0.045, 0.014), vec3(0.075, 0.175, 0.030), vec3(0.115, 0.215, 0.028),
    vec3(0.036, 0.120, 0.022), vec3(0.110, 0.210, 0.018), vec3(0.062, 0.140, 0.020), vec3(0.092, 0.180, 0.022),
    vec3(0.088, 0.190, 0.024), vec3(0.038, 0.118, 0.032), vec3(0.082, 0.180, 0.030), vec3(0.080, 0.175, 0.020),
    vec3(0.165, 0.275, 0.028), vec3(0.155, 0.205, 0.028), vec3(0.105, 0.215, 0.024), vec3(0.115, 0.180, 0.030));

// No two plants have the same green.
vec3 greened(vec3 c, float hue) {
    return c * mix(vec3(0.80, 0.90, 1.20), vec3(1.32, 1.06, 0.72), hue);
}

// What light becomes on its way through a leaf: blue and red stay in it.
vec3 through_leaf(vec3 base) {
    return base * vec3(1.55, 1.75, 0.45) + vec3(0.010, 0.016, 0.0);
}
