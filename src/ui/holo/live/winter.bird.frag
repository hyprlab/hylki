// Feathers, horn and eyes in the light of this wood.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
flat in vec3 vColor;
const int DOWN = 20, VANE = 21, HORN = 22;

void main() {
    int kind = int(vTint.x);
    float open = fract(vTint.x) / 0.9, side_ = abs(vTint.y), t = vTint.w, gloss = 0.0, through = 0.0;
    vec3 off = vAt - uEye, n = normalize(vFaces), base = vColor;
    float far = length(off);
    vec3 dir = off / far;
    if (dot(n, dir) > 0.0) n = -n;
    if (kind == DOWN) {
        // Dark at the root, where the next one lies over it.
        base *= mix(0.80, 1.06, smoothstep(0.15, 0.85, t));
        through = 0.35;
    } else if (kind == VANE) {
        base *= mix(0.72, 1.0, smoothstep(0.0, 0.5, t));
        base = mix(base, base * 1.9 + 0.012, smoothstep(0.62, 0.95, side_) * 0.75);
        base = mix(base, base * 0.45, smoothstep(0.10, 0.03, side_) * 0.7);
        gloss = 0.05;
        through = 0.30;
    } else {
        gloss = kind == HORN ? 0.15 : 0.9;
    }
    float sun = sun_at(vAt, 0.022).x, faces_ = dot(n, SUN);
    vec3 light = base * (SUNLIGHT * uBright * sun * (max(faces_, 0.0) + through * max(-faces_, 0.0)) + SKYLIGHT * open * (0.75 + 0.25 * n.z));
    // The snow below and around it throws much of the day back.
    light += base * vec3(0.24, 0.27, 0.36) * (0.45 + 0.55 * open) * (1.0 - 0.35 * n.z);
    vec3 back = reflect(dir, n);
    light += gloss * (SUNLIGHT * uBright * sun * pow(max(dot(back, SUN), 0.0), 60.0) + 0.25 * SKYLIGHT * smoothstep(0.1, 0.9, back.z));
    // Against the sun its rim lights up.
    float rim = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 3.0) * pow(max(dot(dir, SUN), 0.0), 2.0);
    light += (base + 0.03) * SUNLIGHT * uBright * sun * rim * 0.9;
    oColor = vec4(shown(airy(light, off)), 1.0);
}
