// Seen from the sun: how far toward it the first thing is that it meets.
in vec3 vRest;
in vec4 vTint;
out vec4 oColor;

void main() {
    if (int(vTint.x) == SPRAY && is_air(vTint)) discard;
    oColor = vec4(dot(vRest, SUN), 0.0, 0.0, 1.0);
}
