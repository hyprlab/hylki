// A part of a bird, where it is and where it was a picture ago.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and how open it lies, across, its color, along
uniform mat4 uSee;
uniform vec2 uShift;
uniform vec4 uIs[3];
uniform vec4 uWas[3];
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
flat out vec3 vColor;
out vec4 vNow;
out vec4 vThen;

vec3 put(vec4 rows[3], vec3 p) {
    vec4 q = vec4(p, 1.0);
    return vec3(dot(rows[0], q), dot(rows[1], q), dot(rows[2], q));
}

void main() {
    vAt = put(uIs, aPos3);
    vFaces = vec3(dot(uIs[0].xyz, aNormal), dot(uIs[1].xyz, aNormal), dot(uIs[2].xyz, aNormal));
    vTint = aTint;
    vec3 c = vec3(floor(aTint.z / 16384.0), mod(floor(aTint.z / 128.0), 128.0), mod(aTint.z, 128.0)) / 127.0;
    vColor = c * c;
    vNow = uSee * vec4(vAt, 1.0);
    vThen = uSee * vec4(put(uWas, aPos3), 1.0);
    gl_Position = vNow + vec4(uShift * vNow.w, 0.0, 0.0);
}
