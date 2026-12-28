// Its scales in the sun, and the light that comes through them.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // which sheet, where on it, and which of its wings
uniform highp sampler2DArray uWings;
out vec4 oColor;

void main() {
    vec3 off = vAt - uEye, n = normalize(vFaces), base;
    float through = 0.0;
    if (vTint.w > 1.5) {
        base = mix(vec3(0.018, 0.014, 0.012), vec3(0.070, 0.052, 0.040), vTint.y);
    } else {
        float layer = floor((fract(vTint.x) - 0.02) / 0.94 * 31.0 + 0.5);
        // The sheet after it is of the other side.
        if (dot(n, off) > 0.0) {
            n = -n;
            layer += 1.0;
        }
        base = texture(uWings, vec3(vTint.yz, layer)).rgb;
        base *= base;
        through = 0.5;
    }
    float open = sunny(vAt.xy) * cloudless(vAt.xy), facing = dot(n, uSun);
    vec3 light = SUNLIGHT * open * (0.10 + 0.80 * max(facing, 0.0) + through * max(-facing, 0.0)) + SKYLIGHT * (0.62 + 0.30 * n.z);
    oColor = vec4(shown(airy(base * light, off)), 1.0);
}
