// What animal.frag calls for, as Ultra has it.
uniform highp sampler3D uBlock;
uniform vec3 uEye;
uniform vec2 uSize;
uniform float uGlow;
uniform float uSecs;
const vec3 LIGHT = SUN;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec2 hash2(vec2 p) {
    return vec2(hash(p), hash(p + 31.7));
}

vec4 block(vec3 p) {
    return textureLod(uBlock, p, 0.0);
}

vec3 blue(vec3 dir) {
    return open_water(dir, -6.0);
}

// Of the waves' light more is known once all of the picture is there.
float caught(vec3 p) {
    return 0.6;
}
