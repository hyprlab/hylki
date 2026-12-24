// Shafts of light: how much of the way from here to the sun is clear of
// clouds, laid over the whole picture as the haze they light up.
in vec3 vDir;
out vec4 oColor;

void main() {
    vec3 dir = normalize(vDir);
    float toward = dot(dir, uSun);
    float open = 0.0, all = 0.0;
    float start = dither(gl_FragCoord.xy);
    for (int i = 0; i < 20; i++) {
        float t = (float(i) + start) / 20.0;
        vec3 at = normalize(mix(dir, uSun, t * 0.94));
        float w = 0.4 + t;
        open += w * (1.0 - smoothstep(0.02, 0.60, clouds(vec3(at.xy, max(at.z, 0.02))).a));
        all += w;
    }
    open /= all;
    float near = 0.30 * pow(max(toward, 0.0), 6.0) + 0.70 * pow(max(toward, 0.0), 22.0);
    float lit = pow(open, 2.6) * near * 0.46;
    lit += 0.10 * pow(max(toward, 0.0), 90.0);
    oColor = vec4(BEAM * lit, 0.0);
}
