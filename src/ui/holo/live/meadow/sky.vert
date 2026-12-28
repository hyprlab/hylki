// The whole picture, as far off as can be: only where nothing stands before
// it is it drawn.
in vec2 aPos;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
out vec3 vDir;

void main() {
    vec2 at = aPos * 2.0 - 1.0;
    vDir = uAhead + at.x * uRight + at.y * uUp;
    gl_Position = vec4(at, 0.9999998, 1.0);
}
