in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
out vec4 oColor;

void main() {
    if (vAt.z < 0.0) discard;
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec3 n = normalize(vFaces);
    if (dot(n, dir) > 0.0) n = -n;
    float fine = texture(uBlock, vAt / vec3(1.7, 1.7, 0.9)).g;
    float sun = dot(n, uSun);
    float toward = max(dot(dir, uSun), 0.0);
    vec3 light;
    if (vTint.x < 0.5) {
        // Bark, ringed where fronds have been.
        float ring = 0.5 + 0.5 * sin(vAt.z * 21.0 + 3.0 * fine);
        vec3 base = mix(vec3(0.085, 0.060, 0.042), vec3(0.27, 0.20, 0.145), 0.65 * ring * ring + 0.35 * fine);
        light = base * (SUNLIGHT * max(sun, 0.0) * 1.1 + SKYLIGHT * 0.9);
    } else if (vTint.x > 2.5) {
        light = vec3(0.14, 0.11, 0.03) * (SUNLIGHT * max(sun, 0.0) + SKYLIGHT);
    } else {
        vec3 base = vTint.x > 1.5 ? vec3(0.27, 0.175, 0.055) : mix(vec3(0.036, 0.120, 0.020), vec3(0.105, 0.215, 0.028), fract(vTint.z * 7.3 + 0.4 * fine));
        // Seen against the sun a leaf glows with what comes through it.
        vec3 through = base * vec3(1.35, 1.15, 0.40) * max(-sun, 0.0) * (0.40 + 0.9 * pow(toward, 4.0));
        light = base * (SUNLIGHT * max(sun, 0.0) + SKYLIGHT * (0.62 + 0.38 * n.z)) + SUNLIGHT * through;
        vec3 h = normalize(uSun - dir);
        light += SUNLIGHT * 0.05 * pow(max(dot(n, h), 0.0), 38.0);
        light *= 0.62 + 0.38 * vTint.y + 0.25 * (fine - 0.5);
    }
    oColor = vec4(shown(airy(light, off, 5200.0)), 1.0);
}
