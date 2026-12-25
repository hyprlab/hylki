// What the parts of the space scene share. Light is reckoned as it adds up
// and only `shown` at the end.
const float TAU = 6.2831853;

uniform highp sampler3D uBlock;
uniform vec3 uStar;      // where the star stands that lights it all
uniform float uSecs;
uniform float uGone;     // how far has been flown, in meters
uniform float uPixel;    // how much a pixel takes in at a distance of 1
uniform int uCount;
uniform vec3 uColors[8];

const vec3 STARLIGHT = vec3(1.00, 0.90, 0.78);

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float dither(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

vec4 block(vec3 p) {
    return textureLod(uBlock, p, 0.0);
}

// The accounts' colors one after the other, 0 to 1 all the way round.
vec3 account(float t) {
    float n = float(uCount);
    float at = fract(t) * n;
    int i = int(floor(at)) % uCount;
    int j = (i + 1) % uCount;
    vec3 c = mix(uColors[i], uColors[j], smoothstep(0.15, 0.85, fract(at)));
    return c * c;
}

// The same as glowing gas has them: no gray in it.
vec3 gas(float t) {
    vec3 c = account(t);
    float l = dot(c, vec3(0.30, 0.55, 0.15));
    c = max(mix(vec3(l), c, 1.35), 0.0);
    return c / (max(c.r, max(c.g, c.b)) + 0.08);
}

// A color a little further round the circle of colors: a cloud has more
// than one, however few accounts there are.
vec3 veer(vec3 c, float by) {
    const vec3 GRAY = vec3(0.57735);
    return max(c * cos(by) + cross(GRAY, c) * sin(by) + GRAY * dot(GRAY, c) * (1.0 - cos(by)), 0.0);
}

// Which of the colors lies this way.
float side_of(vec3 dir) {
    return 0.5 + 0.42 * dir.x / max(dir.y, 0.25);
}

vec3 shown(vec3 c) {
    c = max(c, 0.0);
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    return pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2));
}
