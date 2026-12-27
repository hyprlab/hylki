// The land and all that stands on it, moved by the wind.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is, how far across, which leaf, how far along it
uniform mat4 uSee;
uniform vec2 uShift;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places, or -1 for the land itself
uniform float uSecs;
uniform float uBefore;   // the moment of the last picture
out vec3 vRest;          // where it is with nothing moving
out vec3 vFaces;
out vec4 vTint;
flat out vec3 vWhich;    // of the places, in two parts, and 0, or -2 for the land
out vec4 vIs;
out vec4 vWas;

// A slow breath of wind, and the quicker play of each leaf in it. `how.w` is
// how much the plant gives way.
vec3 blown(float secs, vec3 off, vec3 at, vec4 how) {
    float breath = 0.5 + 0.5 * sin(0.45 * secs + 0.05 * at.x - 0.03 * at.y);
    breath = 0.35 + 0.65 * breath * (0.7 + 0.3 * sin(1.3 * secs + how.y));
    float tall = off.z / 10.0;
    vec3 by = vec3(-0.80, -0.25, 0.0) * tall * tall * how.w * (0.32 * breath + 0.09 * sin(1.15 * secs + how.y));
    int kind = int(aTint.x + 0.002);
    if (kind == BARK || kind == NUT || kind == DRIFT || kind == ROCK) return by;
    // A palm's leaf sways as a whole, and each strip of it flutters; what is
    // low and small only trembles.
    bool palm = kind == PALM || kind == STALK;
    float along = aTint.w * aTint.w * (palm && how.w > 0.9 ? 1.0 : 0.30), phase = aTint.z * 6.2831853 + how.y;
    by.z += along * how.w * (0.13 * sin(1.7 * secs + phase) + 0.07 * sin(2.9 * secs + 1.7 * phase)) * breath;
    by.xy -= along * how.w * vec2(0.24, 0.10) * breath * (0.6 + 0.4 * sin(2.1 * secs + phase));
    if (kind == PALM && how.w > 0.9) by += fract(aTint.x + 0.002) * 0.045 * vec3(0.4, 0.3, 1.0) * sin(4.3 * secs + phase + 9.0 * aTint.w + 2.0 * aTint.y) * breath;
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
        vec4 place = texelFetch(uPlaces, at, 0), how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
        mat3 turn = turned(place, standing(how));
        vec3 off = turn * (aPos3 * how.x);
        vRest = is = was = place.xyz + off;
        if (how.w > 0.0) {
            is += blown(uSecs, off, place.xyz, how);
            was += blown(uBefore, off, place.xyz, how);
        }
        vFaces = turn * aNormal;
        vWhich = vec3(at / ivec2(1, 2), 0.0);
    }
    vIs = uSee * vec4(is, 1.0);
    vWas = uSee * vec4(was, 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
