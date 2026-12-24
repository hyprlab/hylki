// The ranges, each paler than the one before it, with mist in the valleys
// between that never quite holds still.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec3 n = normalize(vFaces);
    float fine = block(vAt / vec3(420.0, 420.0, 300.0)).g;
    vec3 base = mix(vec3(0.006, 0.024, 0.050), vec3(0.020, 0.060, 0.100), fine);
    base = mix(base, vec3(0.060, 0.105, 0.150), smoothstep(1.5, 3.0, vTint.x) * smoothstep(0.85, 0.55, n.z));
    vec3 light = base * (0.55 + 1.15 * max(n.z, 0.0) + 0.55 * max(dot(n, normalize(vec3(-0.5, -0.5, 0.6))), 0.0));
    vec3 haze = gray(normalize(vec3(dir.xy, 0.035))) * vec3(0.80, 0.90, 1.0);
    // Far off, and low down.
    float gone = 1.0 - exp(-pow(far / 9500.0, 1.5));
    vec2 q = vAt.xy / vec2(3100.0, 1500.0);
    float bank = 0.62 * block(vec3(q * 0.8 + vec2(0.0042, 0.0) * uSecs, 0.10 + 0.0018 * uSecs)).b
               + 0.38 * block(vec3(q * 2.7 + vec2(0.0075, 0.001) * uSecs, vAt.z / 1500.0)).b;
    float top = far * (-0.060 + 0.100 * smoothstep(0.30, 0.78, bank));
    float low = smoothstep(top, top - 0.050 * far, vAt.z + 60.0 * (fine - 0.5));
    light = mix(light, haze, gone);
    light = mix(light, haze * 0.80, 0.78 * low);
    oColor = vec4(shown(light), 1.0);
}
