// A butterfly on its own square, as the sun sees it.
in vec3 aPos3;
in vec4 aTint;
uniform int uWhich;

void main() {
    vec3 n, to = (winged(aPos3, aTint.w, uHeldIs, uWingsIs, n) - uBirds[uWhich].xyz) / uBirds[uWhich].w;
    gl_Position = vec4(dot(to, CAST_X), dot(to, CAST_Y), -dot(to, SUN), 1.0);
}
