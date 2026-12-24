// The open water, and the surface from below: it mirrors the blue but for
// where a wave leans far enough to let the sky in.
void main() {
    vec3 dir = normalize(vDir);
    vec3 c = blue(dir);
    if (dir.z > 0.01) {
        float far = -uEye.z / dir.z;
        vec2 p = uEye.xy + dir.xy * far;
        vec2 lean = block(vec3(p * 0.050 + vec2(0.010, 0.016) * uSecs, 0.020 * uSecs)).ga - 0.45;
        lean += 0.55 * (block(vec3(p.yx * 0.135 + vec2(-0.022, 0.030) * uSecs, 0.035 * uSecs + 0.4)).ga - 0.45);
        float wave = dot(lean, normalize(dir.xy)) + 0.8 * dir.z;
        float near = exp(-far * 0.045);
        vec3 sky = vec3(0.20, 0.80, 0.92);
        vec2 sun_at = p - (uEye.xy - LIGHT.xy / LIGHT.z * uEye.z * 1.55);
        float sun = exp(-dot(sun_at, sun_at) / 60.0);
        c = mix(c, sky, smoothstep(0.16, 0.62, wave) * near * 0.80);
        float glint = net(mod(p * 0.62, TAU) - 250.0, 0.42 * uSecs + 11.0);
        c += vec3(0.80, 1.10, 1.05) * glint * near * (0.16 + 1.2 * sun) + vec3(1.0, 1.45, 1.30) * sun * near * (0.22 + 0.9 * smoothstep(0.2, 0.6, wave));
    }
    oColor = vec4(shown(c), 1.0);
}
