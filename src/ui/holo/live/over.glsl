// What the shaders have in common that draw what moves over the plates.
in vec3 vDir;
out vec4 oColor;

const float TAU = 6.2831853;

uniform highp sampler3D uBlock;
uniform highp sampler2D uPlateA;
uniform highp sampler2D uPlateB;
uniform highp sampler2D uPlateC;
uniform highp sampler2D uPlateD;
uniform highp sampler2D uSoft;
uniform vec2 uFit;
uniform vec2 uSize;
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform float uSecs;
uniform float uExposure;

// Where on the plates this point is.
vec2 on_plate() {
    return 0.5 + (gl_FragCoord.xy / uSize - 0.5) * uFit;
}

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

mat2 turn(float a) {
    float s = sin(a), c = cos(a);
    return mat2(c, s, -s, c);
}

vec3 shown(vec3 c) {
    c = max(c * uExposure, 0.0);
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    return pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2));
}
