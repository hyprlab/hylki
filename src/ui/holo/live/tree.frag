// Leaves, needles and bark in the sun.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vOwn;
out vec4 oColor;

void main() {
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    float open = cloudless(vOwn.xy), toward = max(dot(dir, uSun), 0.0);
    vec3 base;
    float through = 0.0;
    if (vTint.x < 0.5) {
        float grain = texture(uBlock, vAt * vec3(2.6, 2.6, 0.45)).g;
        base = mix(vec3(0.075, 0.058, 0.042), vec3(0.300, 0.240, 0.180), grain);
        // Moss on the side away from the sun.
        base = mix(base, vec3(0.070, 0.095, 0.022), 0.55 * smoothstep(0.1, -0.6, dot(n, uSun)) * smoothstep(0.35, 0.6, grain));
    } else if (vTint.x < 1.5 || vTint.x > 2.5) {
        base = mix(vec3(0.020, 0.062, 0.010), vec3(0.072, 0.132, 0.014), clamp(0.60 * vOwn.z + 0.45 * vTint.z, 0.0, 1.0));
        through = 1.0;
        if (vTint.x > 2.5) {
            // Leaves upon leaves, as many as there are, and gaps at the rim.
            float some = texture(uBlock, vAt / 1.9).g, small = texture(uBlock, vAt / 0.83 + 0.4).g;
            float cover = 0.5 * some + 0.5 * small;
            if (cover < 0.40 + 0.16 * (1.0 - abs(dot(n, dir)))) discard;
            base *= 0.35 + 1.5 * smoothstep(0.38, 0.66, cover);
            n = normalize(n + 1.5 * (texture(uBlock, vAt / 1.1).gag - 0.47));
        }
    } else {
        base = mix(vec3(0.012, 0.038, 0.017), vec3(0.036, 0.078, 0.026), 0.5 * vOwn.z + 0.5 * vTint.z);
        through = 0.25;
    }
    float lies = vTint.y;
    float faces = dot(n, uSun);
    // Lit from behind the leaves glow, the more the thinner the crown is.
    vec3 light = SUNLIGHT * open * lies * (0.95 * max(faces, 0.0) + through * (0.10 + 0.55 * pow(toward, 3.0) * max(0.35 - 0.3 * faces, 0.0) + 0.22 * max(-faces, 0.0) * lies) * vec3(1.05, 1.10, 0.35));
    light += SKYLIGHT * (0.50 + 0.42 * n.z) * (0.18 + 0.82 * lies) * (vTint.x < 0.5 ? 1.7 : 1.0);
    // What the grass throws back up.
    light += vec3(0.16, 0.24, 0.05) * max(-n.z, 0.0) * open;
    oColor = vec4(shown(airy(base * light, off)), 1.0);
}
