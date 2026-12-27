// A part of a bird, where it is and where it was a picture ago.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and how open it lies, across, its color, along
uniform mat4 uSee;
uniform vec2 uShift;
uniform vec4 uIs[3];
uniform vec4 uWas[3];
uniform int uBends;      // 1 for a skin, which is held in several places
uniform vec4 uHeld[33];
uniform vec4 uHeldWas[33];
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vColor;
out vec4 vNow;
out vec4 vThen;

vec3 put(vec4 rows[3], vec3 p) {
    vec4 q = vec4(p, 1.0);
    return vec3(dot(rows[0], q), dot(rows[1], q), dot(rows[2], q));
}

void main() {
    vec4 is[3] = vec4[3](uIs[0], uIs[1], uIs[2]), was[3] = vec4[3](uWas[0], uWas[1], uWas[2]);
    vTint = aTint;
    if (uBends > 0) {
        // How far up the neck it is, and how far along its feather.
        float up = floor(aTint.w) / 255.0 * 10.0;
        int k = min(int(up), 9);
        for (int r = 0; r < 3; r++) {
            is[r] = mix(uHeld[3 * k + r], uHeld[3 * k + 3 + r], up - float(k));
            was[r] = mix(uHeldWas[3 * k + r], uHeldWas[3 * k + 3 + r], up - float(k));
        }
        vTint.w = fract(aTint.w) / 0.99;
    }
    vAt = put(is, aPos3);
    vFaces = vec3(dot(is[0].xyz, aNormal), dot(is[1].xyz, aNormal), dot(is[2].xyz, aNormal));
    vec3 c = vec3(floor(aTint.z / 16384.0), mod(floor(aTint.z / 128.0), 128.0), mod(aTint.z, 128.0)) / 127.0;
    vColor = c * c;
    vNow = uSee * vec4(vAt, 1.0);
    vThen = uSee * vec4(put(was, aPos3), 1.0);
    gl_Position = vNow + vec4(uShift * vNow.w, 0.0, 0.0);
}
