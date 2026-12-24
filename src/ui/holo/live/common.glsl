// What all the live scenes share: their air, their clouds and how light
// becomes color. Light is reckoned as it adds up and only `shown` at the end.
const float TAU = 6.2831853;

uniform highp sampler3D uBlock;       // red billows, green frayed edges
uniform highp sampler2D uCloudsWas;
uniform highp sampler2D uCloudsNow;
uniform float uCloudsMix;
uniform vec2 uSpan;
uniform vec3 uSun;
uniform float uSecs;
uniform vec3 uEye;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// Even noise over the pixels, for steps that would show as bands.
float dither(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

// The clouds one way: their light, and how much they cover.
vec4 clouds(vec3 dir) {
    vec2 at = vec2(0.5 + 0.5 * atan(dir.x, dir.y) / uSpan.x, asin(clamp(dir.z, 0.0, 1.0)) / uSpan.y);
    at.y = 1.0 - abs(1.0 - at.y); // past its top the map is mirrored
    vec4 c = mix(texture(uCloudsWas, at), texture(uCloudsNow, at), uCloudsMix);
    return vec4(c.rgb * c.rgb * 3.0, c.a);
}

uniform float uExposure;

vec3 shown(vec3 c) {
    c = max(c * uExposure, 0.0);
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    return pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2));
}
