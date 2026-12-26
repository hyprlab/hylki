// Seen from the sun: how high the first thing is that it meets.
in vec3 vRest;
in vec4 vTint;
flat in float vHue;
uniform sampler2D uLeaves;
out vec4 oColor;

void main() {
    if (vHue >= 0.0 && int(vTint.y + 0.5) == 10 && texture(uLeaves, vTint.xz).r < 0.4) discard;
    oColor = vec4(vRest.z, 0.0, 0.0, 1.0);
}
