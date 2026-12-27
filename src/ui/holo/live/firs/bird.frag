// Feathers: soft ones that fray at their edge, and long ones with a shaft and
// a pale rim. Horn and eyes are smooth.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
flat in vec3 vColor;
in vec4 vNow;
in vec4 vThen;
uniform vec3 uEye;

void main() {
    int kind = int(vTint.x);
    float open = fract(vTint.x) / 0.9, v = vTint.y, t = vTint.w, side_ = abs(v), gloss = 0.0, through = 0.0;
    vec3 off = vAt - uEye, n = normalize(vFaces), base = vColor;
    if (dot(n, off) > 0.0) n = -n;
    if (kind == DOWN) {
        // Dark at the root, where the next one lies over it.
        base *= mix(0.80, 1.06, smoothstep(0.15, 0.85, t));
        base *= 1.0 + 0.10 * sin(v * 26.0 + t * 9.0);
        through = 0.30;
    } else if (kind == VANE) {
        float shaft = smoothstep(0.10, 0.03, side_), rim = smoothstep(0.62, 0.95, side_);
        base *= mix(0.72, 1.0, smoothstep(0.0, 0.5, t)) * (1.0 + 0.07 * sin(t * 90.0 - side_ * 14.0));
        base = mix(base, base * 1.9 + 0.012, rim * 0.75);
        base = mix(base, base * 0.45, shaft * 0.7);
        gloss = 0.22;
        through = 0.25;
    } else if (kind == HORN) {
        gloss = 0.50;
        base *= 1.0 - 0.45 * smoothstep(0.55, 1.0, t);
    } else {
        gloss = 1.2;
    }
    oBase = vec4(base, through);
    oFaces = vec4(gloss, open, 0.0, -4.0);
    oGlow = vec4(moved(vNow, vThen), folded(n));
    oPlace = vec4(vAt, 2.0 + 0.7 * min(gloss, 1.0));
}
