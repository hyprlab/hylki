// The bed and what grows on it, near enough to be looked at. Soft ones give
// way to the swell.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform vec2 uShift;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places, or -1 for the bed itself
uniform float uSecs;
uniform float uBefore;   // the moment of the last picture
out vec3 vRest;          // where it is with nothing moving
out vec3 vFaces;
out vec4 vTint;
flat out vec3 vWhich;    // of the places, in two parts, and -1, or -2 for the bed
out vec4 vIs;
out vec4 vWas;

vec2 sway(float secs, float own, vec2 at) {
    return vec2(sin(0.95 * secs + 0.5 * at.x + 0.35 * own) + 0.35 * sin(2.1 * secs + 1.3 * own + at.y), 0.7 * cos(0.75 * secs + 0.6 * at.y + 0.3 * own) + 0.3 * sin(1.7 * secs + 2.0 * own));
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
        mat3 stands = standing(how), turn = turned(place, stands);
        vRest = place.xyz + turn * (aPos3 * how.x);
        float t = how.w * max(aPos3.z, 0.0), own = 6.2831853 * aPos3.x + 4.0 * aPos3.y;
        float far = how.x * (t * t * 0.42 + 0.035 * t);
        is = vRest + stands * vec3(far * sway(uSecs, own, place.xy), 0.0);
        was = vRest + stands * vec3(far * sway(uBefore, own, place.xy), 0.0);
        vFaces = turn * aNormal;
        vWhich = vec3(at / ivec2(1, 2), -1.0);
    }
    vIs = uSee * vec4(is, 1.0);
    vWas = uSee * vec4(was, 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
