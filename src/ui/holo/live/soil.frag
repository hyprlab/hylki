// The ground under the grass, and the grass itself where it is too far off
// for blades.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
out vec4 oColor;

void main() {
    vec3 n = normalize(vFaces);
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec2 p = vAt.xy;
    vec3 base = flowered(green(p), p, smoothstep(20.0, 70.0, far));

    // Tufts: noise as fine as the distance lets be seen.
    // Read sharper than the card would at so low an angle.
    vec4 a = texture(uBlock, vec3(p / 9.0, 0.5), -1.5), b = texture(uBlock, vec3(p / 2.3, 0.2), -1.5), c = texture(uBlock, vec3(p / 38.0, 0.9));
    float tuft = mix(b.g, a.g, smoothstep(30.0, 130.0, far));
    tuft = mix(tuft, c.g, smoothstep(180.0, 700.0, far));
    tuft = (tuft - 0.46) * 1.5;
    // They stand up against the light.
    n = normalize(n + vec3(0.55 * (a.ga - 0.48) + 0.45 * (c.ga - 0.48), 0.0));

    vec2 worn = track(p);
    vec3 earth = mix(vec3(0.150, 0.105, 0.060), vec3(0.330, 0.250, 0.155), b.g * 0.9 + 0.3 * (a.a - 0.5));
    // Pebbles.
    earth *= 0.80 + 0.55 * smoothstep(0.50, 0.75, texture(uBlock, vec3(p / 0.55, 0.3), -1.5).g);
    base = mix(base, base * vec3(1.35, 1.12, 1.1), 0.7 * worn.y);

    float open = sunny(p) * cloudless(p);
    float toward = max(dot(dir, uSun), 0.0);
    float facing = clamp(dot(n, uSun) * 0.92 + 0.12, 0.0, 1.0);
    // Light that comes through the blades, seen against the sun.
    vec3 light = SUNLIGHT * open * (facing + 0.34 * pow(toward, 3.0) * vec3(0.92, 1.05, 0.30) * (1.0 - worn.x));
    light += SKYLIGHT * (0.55 + 0.45 * n.z) * (0.75 + 0.25 * open);
    // Under the near blades it is dark.
    float under = mix(0.36, 0.86, smoothstep(9.0, 90.0, far));
    under = mix(under, 0.95, worn.y * 0.6);
    vec3 color = base * light * under * (1.0 + 0.62 * tuft) * (1.0 + 0.10 * gust(p) * open);
    color = mix(color, earth * light * (0.82 + 0.35 * tuft), 0.92 * worn.x);
    oColor = vec4(shown(airy(color, off)), 1.0);
}
