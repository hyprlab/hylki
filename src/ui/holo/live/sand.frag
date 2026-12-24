// The beach, and the land behind it.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how far from the shore, to the land
out vec4 oColor;

uniform highp sampler2D uShade;
uniform vec4 uShaded;    // what of the ground that covers: corner and size

float grain(vec2 p) {
    float broad = texture(uBlock, vec3(p / 6.1, 0.35)).a;
    float ripple = sin(p.x * 3.3 - p.y * 1.7 + 8.0 * texture(uBlock, vec3(p / 11.0, 0.7)).b);
    return 0.110 * broad + 0.020 * ripple + 0.026 * texture(uBlock, vec3(p / 1.4, 0.1)).g;
}

void main() {
    if (vAt.z < -0.4) discard;
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    float e = 0.05 + 0.004 * far;
    float here = grain(vAt.xy);
    vec2 slope = vec2(grain(vAt.xy + vec2(e, 0.0)) - here, grain(vAt.xy + vec2(0.0, e)) - here) / e;
    float inland = vTint.x;
    float level = swash(vAt.xy);
    float lie = texture(uBlock, vec3(vAt.xy / 7.0, 0.5)).b;
    float damp = 1.0 - smoothstep(0.075, 0.30, vAt.z + 0.10 * (lie - 0.5));
    float wet = 1.0 - smoothstep(-0.01, 0.055, vAt.z - max(level, 0.045 * sin(0.62 * uSecs - 0.9 - 0.045 * vAt.y)));
    vec3 n = normalize(normalize(vFaces) - vec3(slope * (1.0 - 0.85 * damp), 0.0) * exp(-far / 90.0));

    float fine = texture(uBlock, vec3(vAt.xy / 0.9, 0.2)).g;
    fine = mix(fine, 0.5, smoothstep(8.0, 45.0, far));
    vec3 base = mix(vec3(0.52, 0.38, 0.25), vec3(0.76, 0.60, 0.43), fine);
    base = mix(base, vec3(0.33, 0.235, 0.15), damp * 0.92);
    // Behind the beach things grow.
    float grown = smoothstep(9.0, 17.0, inland + 7.0 * (texture(uBlock, vec3(vAt.xy / 19.0, 0.9)).a - 0.5));
    base = mix(base, mix(vec3(0.035, 0.075, 0.016), vec3(0.10, 0.14, 0.035), texture(uBlock, vec3(vAt.xy / 2.7, 0.4)).g), grown);

    float shade = textureLod(uShade, (vAt.xy - uShaded.xy) / uShaded.zw, 1.5).a;
    float open = 1.0 - 0.85 * shade;
    float facing = clamp((dot(n, uSun) + 0.06) * 2.3, 0.0, 1.0);
    vec3 light = base * (SUNLIGHT * open * facing * 0.80 + SKYLIGHT * (0.72 + 0.28 * n.z));
    // Wet sand holds the sky.
    float cosine = max(-dir.z, 0.02);
    float shine = (0.05 + 0.95 * pow(1.0 - cosine, 5.0)) * (0.30 * damp + 0.70 * wet);
    vec3 r = reflect(dir, normalize(vec3(n.xy * 0.35, 1.0)));
    vec4 c = clouds(r);
    light = mix(light, sky(r) * (1.0 - c.a) + c.rgb, shine);
    light += SUNLIGHT * wet * open * 0.5 * pow(max(dot(r, uSun), 0.0), 120.0);
    oColor = vec4(shown(airy(light, off, 5200.0)), 1.0);
}
