// Only whether a coral is there at a point: a fan is a net of twigs.
in vec3 vAt;
in vec4 vTint;
in float vHue;
uniform sampler2D uLeaves;

const int FAN = 10;

// Far off the net is finer than a point: it closes then.
void main() {
    if (vHue >= 0.0 && int(vTint.y + 0.5) == FAN) {
        float shut = smoothstep(0.0040, 0.0110, distance(vAt, uEye) / uSize.y);
        if (texture(uLeaves, vTint.xz).r < mix(0.45, 0.24, shut)) discard;
    }
    oColor = vec4(1.0);
}
