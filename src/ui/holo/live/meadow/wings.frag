// Its scales in the sun, and the light that comes through them.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // which sheet, where on it, and which of its wings
uniform highp sampler2DArray uWings;
out vec4 oColor;

void main() {
    vec3 off = vAt - uEye, n = normalize(vFaces);
    vec3 base = mix(DARK[BODY], PALE[BODY], vTint.y);
    float through = 0.0, far = length(off);
    if (vTint.w < 1.5) {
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
    vec3 c = lit(base, n, off / far, sunny(vAt.xy) * cloudless(vAt.xy, uSecs), 1.0, through, 0.08, false);
    oColor = vec4(shown(through_air(c, off / far, far, max(vAt.z, 0.0))), 1.0);
}
