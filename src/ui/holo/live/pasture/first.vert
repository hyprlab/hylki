// The ground, what grows on it and what lies behind it. Grass bends to the
// gusts that run over the field, each blade a little in its own time.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and which, how far across, how open, how far along
uniform mat4 uSee;
uniform vec2 uShift;
uniform highp sampler2D uPlaces;
uniform highp sampler2D uGusts;
uniform int uFirst;      // of the table's places, or -1 for the ground itself
uniform float uSecs;
uniform float uBefore;   // the moment of the last picture
out vec3 vRest;          // where it is with nothing moving
out vec3 vFaces;
out vec4 vTint;
flat out vec3 vWhich;    // of the places, in two parts, and 0, or -2 for the ground
out vec4 vIs;
out vec4 vWas;

void main() {
    vRest = aPos3;
    vFaces = aNormal;
    vTint = aTint;
    vWhich = vec3(0.0, 0.0, -2.0);
    vec3 is = aPos3, was = aPos3;
    if (uFirst >= 0) {
        int n = uFirst + gl_InstanceID;
        ivec2 at = ivec2(n % 1024, n / 1024 * 2);
        vec4 place = texelFetch(uPlaces, at, 0), how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
        mat3 turn = turned(place, standing(how));
        vec3 off = turn * (aPos3 * how.x);
        vRest = place.xyz + off;
        is = was = vRest;
        vFaces = turn * aNormal;
        if (how.w > 0.0) {
            vec4 gust = blown(uGusts, place.xy);
            // Blades each for itself, but a flower with all of its petals.
            float own = (aTint.x < 1.0 ? 5.0 * fract(aTint.x * 13.0) : 0.0) + how.y;
            is += bent(off, gust.xz, own, how.w, uSecs);
            was += bent(off, gust.yw, own, how.w, uBefore);
            // Laid over, it shows more of its side to the sky.
            vFaces = normalize(vFaces + vec3(DOWNWIND * 0.5, 0.35) * gust.x * smoothstep(0.05, 0.40, off.z));
        }
        vWhich = vec3(at / ivec2(1, 2), 0.0);
    }
    vIs = uSee * vec4(is, 1.0);
    vWas = uSee * vec4(was, 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
