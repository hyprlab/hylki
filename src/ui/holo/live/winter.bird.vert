// A part of a bird, where its bird has it.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and how open it lies, across, its color, along
uniform mat4 uSee;
uniform vec4 uIs[3];
uniform float uFlat;     // 1 as the sun sees it
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
flat out vec3 vColor;

void main() {
    vec4 p = vec4(aPos3, 1.0);
    vAt = vec3(dot(uIs[0], p), dot(uIs[1], p), dot(uIs[2], p));
    vFaces = vec3(dot(uIs[0].xyz, aNormal), dot(uIs[1].xyz, aNormal), dot(uIs[2].xyz, aNormal));
    vTint = aTint;
    vec3 c = vec3(floor(aTint.z / 16384.0), mod(floor(aTint.z / 128.0), 128.0), mod(aTint.z, 128.0)) / 127.0;
    vColor = c * c;
    vec3 s = from_sun(vAt);
    gl_Position = uFlat > 0.5 ? vec4(s.xy * 2.0 - 1.0, 1.0 - 2.0 * s.z, 1.0) : uSee * vec4(vAt, 1.0);
}
