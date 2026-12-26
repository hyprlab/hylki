// The soil and all that grows on it. Leaves give way to the air, and nod when
// a large drop hits them.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and which, then by that (see leaf.rs)
uniform mat4 uSee;
uniform vec2 uShift;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places, or -1 for the soil itself
uniform float uSecs;
uniform float uBefore;   // the moment of the last picture
uniform float uRain;
out vec3 vRest;          // where it is with nothing moving
out vec3 vFaces;
out vec4 vTint;
flat out vec3 vWhich;    // of the places, in two parts, and 0, or -2 for the soil
out vec4 vIs;
out vec4 vWas;

const float PETAL = 8.0;

vec3 stirred(float secs, vec3 off, vec3 at, vec4 how) {
    bool hangs = how.w > 1.5;
    float reach = dot(off, off) * (hangs ? 0.20 : 1.0) * min(how.w, 1.0);
    float time = 0.75 * secs + how.y, gust = 0.55 + 0.45 * sin(0.21 * secs + 0.35 * at.x + 0.2 * at.y);
    vec3 by = vec3(min(reach, 6.0) * 0.0060 * gust * vec2(sin(time + 0.7 * at.x) + 0.4 * sin(2.3 * time), cos(0.8 * time + 0.5 * at.y)), 0.0);
    if (aTint.x < PETAL) return by;
    // Each leaf by itself, the more the farther along it.
    float which = fract(aTint.x) * 17.0 + how.y, along = aTint.w * aTint.w, size = min(aTint.z * how.x, 1.0);
    float beat = secs * (0.10 + 0.09 * fract(which * 3.1)) + which, since = fract(beat) * 6.0;
    float hit = step(0.45, fract(sin(floor(beat) * 12.9898 + which) * 43758.5453)) * (0.20 + 1.6 * uRain);
    by.z -= along * size * (0.15 * hit * exp(-since * 1.5) * sin(since * 8.0) + 0.013 * sin(2.1 * secs + which * 5.0));
    by.xy += along * size * 0.012 * vec2(sin(1.7 * secs + which * 3.0), cos(1.4 * secs + which * 4.0));
    return by;
}

void main() {
    vRest = aPos3;
    vFaces = aNormal;
    vTint = aTint;
    vWhich = vec3(0.0, 0.0, -2.0);
    vec3 is = aPos3, was = aPos3;
    if (uFirst >= 0) {
        ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
        vec4 place = texelFetch(uPlaces, at, 0);
        vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
        mat3 turn = turned(place, standing(how));
        vec3 off = turn * (aPos3 * how.x);
        vRest = place.xyz + off;
        is = was = vRest;
        if (how.w > 0.0) {
            is += stirred(uSecs, off, place.xyz, how);
            was += stirred(uBefore, off, place.xyz, how);
        }
        vFaces = turn * aNormal;
        vWhich = vec3(at / ivec2(1, 2), 0.0);
        vTint.z = aTint.x < PETAL ? aTint.z : aTint.z * how.x;
    }
    vIs = uSee * vec4(is, 1.0);
    vWas = uSee * vec4(was, 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
