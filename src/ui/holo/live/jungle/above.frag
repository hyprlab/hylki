// Seen from the sun: how high the first thing is that it meets.
in vec3 vRest;
out vec4 oColor;

void main() {
    oColor = vec4(vRest.z, 0.0, 0.0, 1.0);
}
