// Seen from the sun: how far toward it the first thing is that it meets.
in vec3 vRest;
out vec4 oColor;

void main() {
    oColor = vec4(dot(vRest, SUN), 0.0, 0.0, 1.0);
}
