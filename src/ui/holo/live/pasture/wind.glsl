// Gusts that run over the grass. gusts.frag draws them once for a picture, as
// they are now and as they were; what grows looks them up there.
const vec2 DOWNWIND = vec2(0.94, 0.34);
const float GUSTED = 72.0;   // how many meters until they go on again

vec4 blown(highp sampler2D gusts, vec2 p) {
    return textureLod(gusts, p / GUSTED, 0.0);
}

// How far something `off` from its foot gives way: with the square of how
// high it is, over and down.
vec3 bent(vec3 off, vec2 gust, float own, float gives, float secs) {
    float high = max(off.z, 0.0), reach = high * high / (0.22 + high);
    float quiver = sin(secs * (2.3 + 1.9 * fract(own * 1.37)) + 6.3 * own) * (0.030 + 0.115 * gust.x) + sin(secs * (5.1 + 2.7 * fract(own * 0.73)) + 9.1 * own) * 0.035 * gust.y;
    vec2 by = DOWNWIND * (0.05 + 0.62 * gust.x) + quiver * vec2(DOWNWIND.y, -DOWNWIND.x) + 0.6 * quiver * DOWNWIND;
    by *= gives;
    return vec3(by * reach, -0.42 * dot(by, by) * reach);
}
