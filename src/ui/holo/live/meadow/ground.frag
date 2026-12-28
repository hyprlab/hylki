// The ground between the tufts, the slopes too far off for any, and the
// mountains: pasture/coat.frag with fewer looks at the noise.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // which of them; for the ground which green, how dry, how sunny; for the others how hollow, how worn
out vec4 oColor;

void main() {
    int kind = int(vTint.x);
    vec3 p = vAt, off = p - uEye, n = normalize(vFaces), base;
    float far = length(off), open = 1.0, sun = 1.0, through = 0.0;
    vec3 dir = off / far;
    if (kind == SOIL) {
        vec4 a = texture(uBlock, p / 0.9, -0.7), f = texture(uBlock, p / 2.7 + 0.6, -0.7), c = texture(uBlock, p / 5.3, -0.7), d = texture(uBlock, p / 23.0, -0.7);
        float tuft = mix(mix(a.g, 0.65 * f.g + 0.35 * c.g, smoothstep(24.0, 70.0, far)), 0.30 * f.g + 0.40 * c.g + 0.30 * d.g, smoothstep(180.0, 420.0, far));
        vec3 earth = mix(mix(DARK[SOIL], PALE[SOIL], a.g), DEAD * 0.55, 0.60 * smoothstep(0.42, 0.62, a.a));
        earth = mix(earth, vec3(0.040, 0.075, 0.014), 0.65 * smoothstep(0.42, 0.62, a.b));
        vec3 grass = grassy(clamp(0.5 + 1.1 * (tuft - 0.5), 0.0, 1.0), clamp(vTint.y + 0.02 + 0.5 * (c.a - 0.5) + 0.3 * (f.a - 0.5), 0.0, 1.0));
        grass = mix(grass, DEAD * vec3(0.90, 0.95, 0.80), 0.45 * (0.06 + vTint.z)) * vec3(1.04, 0.95, 0.74);
        float grown = smoothstep(3.0, 20.0, far);
        base = mix(earth, grass, grown);
        open = mix(0.30, mix(0.52, 1.0, smoothstep(0.22, 0.72, tuft)), grown);
        n = normalize(n + vec3(mix(0.7 * (a.ga - 0.47), 0.80 * (f.ga - 0.47) + 0.50 * (c.ga - 0.47) + 0.40 * (d.ga - 0.47), grown), 0.0));
        through = 0.55 * grown;
        sun = vTint.w * cloudless(p.xy, uSecs) * mix(0.35, 0.10 + 0.72 * open, grown);
        if (far < 7.0) sun *= past_flies(p);
    } else {
        const float TALL = 0.62;
        float z = (p.z + 45.0) / TALL, hollow = vTint.y, wear = vTint.z;
        vec4 wide = texture(uBlock, p / 830.0), mid = texture(uBlock, p / 270.0), fine = texture(uBlock, kind == HILL ? p / 91.0 : vec3(p.xy / 74.0, z / 420.0));
        if (kind == HILL) {
            base = mix(vec3(0.062, 0.128, 0.022), vec3(0.150, 0.190, 0.045), clamp(0.6 * wide.b + 0.7 * (mid.a - 0.2), 0.0, 1.0));
            base = mix(base, vec3(0.034, 0.080, 0.020), 0.70 * smoothstep(0.54, 0.64, fine.b)) * (0.72 + 0.56 * fine.g);
            n = normalize(n + vec3(0.34 * (mid.ga - 0.48) + 0.26 * (fine.ga - 0.48), 0.0));
            through = 0.35;
        } else {
            // Gullies too fine for the mesh run down its faces.
            vec4 thin = texture(uBlock, vec3(p.xy / 31.0, z / 190.0));
            vec3 rough_ = vec3(0.72 * (fine.ga - 0.47) + 0.66 * (thin.ga - 0.47) + 0.40 * (mid.ga - 0.47), 0.0), steep = normalize(vec3(n.xy, n.z * TALL)), smooth_ = n;
            n = normalize(n + rough_);
            float layers = 0.5 + 0.5 * sin(z / 15.0 + 9.0 * wide.b + 2.4 * mid.g + 1.5 * fine.g);
            vec3 rock = mix(DARK[RANGE], PALE[RANGE], clamp(0.46 * thin.g + 0.30 * fine.g + 0.26 * layers + 0.35 * (wear - 0.5), 0.0, 1.0));
            rock *= mix(vec3(0.92, 0.97, 1.08), vec3(1.16, 1.0, 0.84), smoothstep(0.35, 0.65, wide.a));
            float ragged = 210.0 * (wide.g - 0.45) + 150.0 * (mid.g - 0.45);
            base = mix(rock, mix(vec3(0.062, 0.098, 0.026), vec3(0.150, 0.150, 0.056), wide.a), smoothstep(0.52, 0.74, normalize(steep + rough_).z + 0.35 * (0.5 - wear)) * (1.0 - smoothstep(430.0, 760.0, z + ragged)));
            float snow = smoothstep(720.0, 960.0, z + 0.7 * ragged + 660.0 * (hollow - 0.5)) * smoothstep(0.47, 0.56, steep.z + 0.58 * (hollow - 0.5) + 0.24 * (fine.g - 0.47) + 0.22 * (thin.g - 0.47) + 0.00018 * (z - 900.0));
            base = mix(base, vec3(0.84, 0.88, 0.94), snow);
            n = normalize(mix(n, smooth_ + 0.35 * rough_, snow));
            open = mix(1.0, 0.36, smoothstep(0.25, 0.95, hollow)) * (0.75 + 0.35 * fine.g);
        }
        sun = cloudless(p.xy * 0.24 + 900.0, uSecs);
    }
    vec3 c = lit(base, n, dir, sun, open, through, 0.0, kind != RANGE);
    oColor = vec4(shown(through_air(c, dir, far, max(p.z, 0.0))), 1.0);
}
