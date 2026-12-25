// The moon, and the rocks that go by.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform vec3 uAhead;
uniform float uGone;
uniform float uSecs;
uniform vec4 uMoon;      // where the moon is, and how large; 0 for the rocks
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vOwn;
out float vWhich;
out float vClear;
out mat3 vRound;         // from the rock's own space to the world

const float DEEP = 150.0;

vec3 about(vec3 p, vec3 axis, float a) {
    return p * cos(a) + cross(axis, p) * sin(a) + axis * dot(axis, p) * (1.0 - cos(a));
}

void main() {
    vec4 spot = uMoon, how = vec4(0.30, 0.10, 0.0, 0.012);
    vClear = 1.0;
    if (uMoon.w == 0.0) {
        int n = uFirst + gl_InstanceID;
        spot = texelFetch(uPlaces, ivec2(n % 1024, n / 1024 * 2), 0);
        how = texelFetch(uPlaces, ivec2(n % 1024, n / 1024 * 2 + 1), 0);
        spot.y = mod(spot.y - uGone, DEEP);
        // They come out of the dark and do not simply appear.
        vClear = smoothstep(DEEP, DEEP * 0.72, spot.y);
    }
    vec3 axis = vec3(sin(how.x) * cos(how.y), sin(how.x) * sin(how.y), cos(how.x));
    float a = how.z + how.w * uSecs;
    vec3 p = about(aPos3, axis, a);
    if (uMoon.w > 0.0) {
        // A ball far from the middle of a picture is drawn out to an egg,
        // which is right and looks wrong.
        vec3 away = normalize(uMoon.xyz), out_ = normalize(away - uAhead * dot(away, uAhead));
        p -= out_ * dot(p, out_) * (1.0 - dot(away, uAhead));
    }
    vAt = spot.xyz + p * spot.w;
    vFaces = about(aNormal, axis, a);
    vRound = mat3(about(vec3(1.0, 0.0, 0.0), axis, a), about(vec3(0.0, 1.0, 0.0), axis, a), about(vec3(0.0, 0.0, 1.0), axis, a));
    vOwn = aPos3;
    vTint = aTint;
    vWhich = how.z;
    gl_Position = uSee * vec4(vAt, 1.0);
}
