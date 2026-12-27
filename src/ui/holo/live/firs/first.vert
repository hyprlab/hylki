// The land, all that stands on it, and the birds.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and how open it lies, then by that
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

// The wind is slow, and what is heavy with snow hardly heeds it.
vec3 stirred(float secs, vec3 off, vec3 at, vec4 how) {
    float time = secs * 0.55 + how.y, out_ = length(off.xy), high = max(off.z, 0.0);
    float gust = 0.5 + 0.5 * sin(secs * 0.13 + 0.12 * at.x);
    vec3 by = vec3(high * min(high, 7.0) * 0.0009 * (0.4 + gust) * vec2(sin(time), 0.7 * cos(0.83 * time)), 0.0);
    by.z = out_ * min(high * 2.0, 1.0) * 0.0060 * (0.3 + gust) * sin(time * 1.9 + 2.4 * atan(off.y, off.x + 1e-5) + high * 1.3);
    return by * how.w;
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
            is += stirred(uSecs, off, place.xyz, how);
            was += stirred(uBefore, off, place.xyz, how);
        }
        vFaces = turn * aNormal;
        vWhich = vec3(at / ivec2(1, 2), 0.0);
    }
    vIs = uSee * vec4(is, 1.0);
    vWas = uSee * vec4(was, 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
