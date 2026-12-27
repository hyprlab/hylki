// A part of a bird, where its bird has it.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and how open it lies, across, its color, along
uniform mat4 uSee;
uniform vec4 uIs[3];
uniform float uFlat;     // 1 as the sun sees it
uniform int uBends;      // 1 for a skin, which is held in several places
uniform vec4 uHeld[33];
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vColor;

void main() {
    vec4 p = vec4(aPos3, 1.0);
    vec4 is[3] = vec4[3](uIs[0], uIs[1], uIs[2]);
    vTint = aTint;
    if (uBends > 0) {
        // How far up the neck it is, and how far along its feather.
        float up = floor(aTint.w) / 255.0 * 10.0;
        int k = min(int(up), 9);
        for (int r = 0; r < 3; r++) is[r] = mix(uHeld[3 * k + r], uHeld[3 * k + 3 + r], up - float(k));
        vTint.w = fract(aTint.w) / 0.99;
    }
    vAt = vec3(dot(is[0], p), dot(is[1], p), dot(is[2], p));
    vFaces = vec3(dot(is[0].xyz, aNormal), dot(is[1].xyz, aNormal), dot(is[2].xyz, aNormal));
    vec3 c = vec3(floor(aTint.z / 16384.0), mod(floor(aTint.z / 128.0), 128.0), mod(aTint.z, 128.0)) / 127.0;
    vColor = c * c;
    vec3 s = from_sun(vAt);
    gl_Position = uFlat > 0.5 ? vec4(s.xy * 2.0 - 1.0, 1.0 - 2.0 * s.z, 1.0) : uSee * vec4(vAt, 1.0);
}
