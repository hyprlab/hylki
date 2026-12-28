// A butterfly as it is and as it was, on its flower or on its way to the next.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // which sheet, where on it, and which of its wings
uniform mat4 uSee;
uniform vec2 uShift;
uniform highp sampler2D uGusts;
uniform float uSecs;
uniform float uBefore;
out vec3 vRest;
out vec3 vFaces;
out vec4 vTint;
out vec4 vIs;
out vec4 vWas;

// It goes along with what it sits on.
vec3 swayed(vec4 wings[3], vec2 gust, float secs) {
    return wings[1].y * bent(vec3(0.0, 0.0, wings[1].z), gust, wings[2].z, wings[2].w, secs);
}

void main() {
    vec3 n;
    vec3 was = winged(aPos3, aTint.w, uHeldWas, uWingsWas, n);
    vRest = winged(aPos3, aTint.w, uHeldIs, uWingsIs, n);
    vFaces = aTint.w > 1.5 ? bodily(aNormal, uHeldIs) : n;
    vTint = aTint;
    vec4 gust = blown(uGusts, uWingsIs[2].xy);
    vIs = uSee * vec4(vRest + swayed(uWingsIs, gust.xz, uSecs), 1.0);
    vWas = uSee * vec4(was + swayed(uWingsWas, gust.yw, uBefore), 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
