// What a thing in the fine winter wood is, as kinds.rs numbers them, and of
// which colors: the drawing and the ray tracing go by the same.
const int SNOW = 0, NEEDLE = 1, SPRAY = 2, SPRUCE = 3, PINE = 4, BIRCH = 5, TWIG = 6, STONE = 7, STRAW = 8, LEAF = 9, GROUND = 10, ICE = 11, BERRY = 12;
const int DOWN = 20, VANE = 21, HORN = 22, EYE = 23;

const vec3 DARK[13] = vec3[13](
    vec3(0.86, 0.89, 0.93), vec3(0.010, 0.026, 0.014), vec3(0.010, 0.026, 0.014), vec3(0.034, 0.026, 0.021), vec3(0.052, 0.036, 0.028),
    vec3(0.42, 0.39, 0.36), vec3(0.042, 0.028, 0.021), vec3(0.036, 0.038, 0.042), vec3(0.230, 0.150, 0.068), vec3(0.150, 0.058, 0.020),
    vec3(0.86, 0.89, 0.93), vec3(0.20, 0.25, 0.30), vec3(0.200, 0.008, 0.006));
const vec3 PALE[13] = vec3[13](
    vec3(0.91, 0.93, 0.95), vec3(0.046, 0.086, 0.032), vec3(0.046, 0.086, 0.032), vec3(0.150, 0.118, 0.096), vec3(0.235, 0.160, 0.120),
    vec3(0.70, 0.67, 0.62), vec3(0.150, 0.104, 0.076), vec3(0.200, 0.198, 0.192), vec3(0.460, 0.335, 0.165), vec3(0.400, 0.190, 0.066),
    vec3(0.91, 0.93, 0.95), vec3(0.46, 0.52, 0.58), vec3(0.460, 0.020, 0.012));
