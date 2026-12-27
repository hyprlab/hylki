// The sky over the woods, as firs/light.frag has it, with thin clouds high up
// that the sun shines through.
void main() {
    vec3 dir = normalize(vDir);
    vec3 c = dome(dir, uBright);
    float toward = max(dot(dir, SUN), 0.0);
    vec2 q = dir.xy / (dir.z + 0.22);
    float a = block(vec3(q * vec2(0.085, 0.24) + vec2(0.0010, 0.0) * uSecs, 0.2)).b, b = block(vec3(q * vec2(0.42, 1.0) + vec2(0.0015, 0.0) * uSecs, 0.6)).g;
    float veil = smoothstep(0.42, 0.95, a + 0.38 * (b - 0.35)) * smoothstep(0.03, 0.30, dir.z);
    c = mix(c, vec3(0.70, 0.72, 0.82) + vec3(1.6, 0.95, 0.50) * uBright * (0.25 * pow(toward, 3.0) + 0.9 * pow(toward, 24.0)), 0.62 * veil);
    c += vec3(60.0, 44.0, 26.0) * uBright * smoothstep(0.99991, 0.99996, toward);
    oColor = vec4(filmed(mix(c, haze(dir, uBright), exp(-max(dir.z, 0.0) * 9.0))), 1.0);
}
