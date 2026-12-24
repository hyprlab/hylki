// The bed under water, in the light that comes down through the waves. How
// deep it lies goes with it: 1 at the surface, 0 at eight meters.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in float vHue;
out vec4 oColor;

// The net of light that waves throw on the bottom.
float net(vec2 p, float t) {
    vec2 i = p;
    float c = 1.0;
    for (int n = 0; n < 4; n++) {
        float s = t * (1.0 - 3.5 / float(n + 1));
        i = p + vec2(cos(s - i.x) + sin(s + i.y), sin(s - i.y) + cos(s + i.x));
        c += 1.0 / length(p / vec2(sin(i.x + s) / 0.005, cos(i.y + s) / 0.005));
    }
    c = 1.17 - pow(c / 4.0, 1.4);
    return pow(abs(c), 8.0);
}

vec3 living(float hue, float tone) {
    vec3 dark, light;
    if (hue < 1.0) { dark = vec3(0.72, 0.13, 0.08); light = vec3(1.00, 0.46, 0.18); }
    else if (hue < 2.0) { dark = vec3(0.30, 0.10, 0.46); light = vec3(0.78, 0.36, 0.74); }
    else if (hue < 3.0) { dark = vec3(0.28, 0.19, 0.06); light = vec3(0.70, 0.55, 0.20); }
    else if (hue < 4.0) { dark = vec3(0.10, 0.20, 0.50); light = vec3(0.30, 0.55, 0.85); }
    else if (hue < 5.0) { dark = vec3(0.75, 0.14, 0.32); light = vec3(1.00, 0.50, 0.58); }
    else { dark = vec3(0.055, 0.065, 0.045); light = vec3(0.20, 0.17, 0.10); }
    return mix(dark, light, tone);
}

void main() {
    if (vAt.z > 0.25) discard;
    vec3 n = normalize(vFaces);
    if (dot(n, uEye - vAt) < 0.0) n = -n;
    float fine = texture(uBlock, vAt / 1.3).g;
    vec3 base;
    if (vHue < 0.0) {
        // Sand, drawn into ripples.
        float lie = texture(uBlock, vec3(vAt.xy / 14.0, 0.3)).b;
        float ripple = sin(vAt.x * 5.0 + 1.6 * vAt.y + 9.0 * lie + 3.0 * texture(uBlock, vec3(vAt.xy / 5.0, 0.6)).a);
        base = mix(vec3(0.66, 0.58, 0.43), vec3(0.88, 0.82, 0.67), clamp(0.5 + 0.28 * ripple + 0.6 * (fine - 0.5), 0.0, 1.0));
        base *= 0.86 + 0.28 * texture(uBlock, vec3(vAt.xy / 31.0, 0.8)).b;
    } else {
        float tone = clamp(fract(vHue) * 0.55 + 0.75 * (fine - 0.35) + 0.40 * vTint.w, 0.0, 1.0);
        base = living(vHue, tone) * (0.25 + 0.85 * vTint.x * vTint.x);
    }
    float deep = clamp(-vAt.z / 8.0, 0.0, 1.0);
    vec2 on = vAt.xy - vec2(0.35, 0.8) * vAt.z;
    float caught = net(mod(on * 1.15, TAU) - 250.0, 0.55 * uSecs + 23.0);
    caught *= smoothstep(0.0, 0.05, deep) * (1.0 - 0.6 * smoothstep(0.1, 0.7, deep));
    float sun = max(dot(n, normalize(vec3(0.30, 0.42, 0.86))), 0.0);
    vec3 light = vec3(1.05, 0.93, 0.80) * sun * (0.72 + 1.15 * min(caught, 1.6)) + vec3(0.36, 0.48, 0.52) * (0.6 + 0.4 * n.z);
    oColor = vec4(sqrt(clamp(base * light * 0.5, 0.0, 1.0)), 1.0 - sqrt(deep));
}
