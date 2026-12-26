// The whole picture. `vDir` is the way each point looks, once the picture has
// been moved by less than a point.
in vec2 aPos;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uShift;
out vec3 vDir;
out vec2 vUv;

void main() {
    vec2 at = aPos * 2.0 - 1.0;
    vUv = aPos;
    vDir = uAhead + (at.x - uShift.x) * uRight + (at.y - uShift.y) * uUp;
    gl_Position = vec4(at, 0.0, 1.0);
}
