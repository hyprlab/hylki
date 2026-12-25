// The whole picture, and which way each point of it lies.
in vec2 aPos;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform float uWide;      // how much more than the window it takes in
out vec3 vDir;
out vec2 vUv;
out vec2 vPart;

void main() {
    vec2 at = aPos * 2.0 - 1.0;
    vDir = uAhead + (at.x * uRight + at.y * uUp) * uWide;
    vUv = aPos;
    vPart = aPos;
    gl_Position = vec4(at, 0.0, 1.0);
}
