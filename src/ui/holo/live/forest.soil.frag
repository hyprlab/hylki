// The ground: moss, wet earth and what has fallen on it.
in vec3 vAt;
in vec3 vFaces;
uniform float uDown;

void main() {
    if (uDown < 0.0 && vAt.z < 0.0) discard;
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    float fine = block(vAt * 1.6).g, broad = block(vAt * 0.23).b, tufts = block(vAt * 6.3).g;
    vec3 base = mix(vec3(0.022, 0.015, 0.009), vec3(0.105, 0.074, 0.044), 0.4 * fine + 0.6 * tufts);
    // Moss in cushions, of more than one green.
    float moss = smoothstep(0.02, 0.26, vAt.z) * smoothstep(0.34, 0.52, broad + 0.40 * (fine - 0.4) + 0.30 * (tufts - 0.45));
    vec3 green = mix(vec3(0.014, 0.040, 0.007), mix(vec3(0.100, 0.170, 0.022), vec3(0.060, 0.150, 0.034), smoothstep(0.35, 0.6, block(vAt * 0.7).a)), smoothstep(0.22, 0.70, tufts));
    base = mix(base, green, moss * 0.92);
    vec3 bent = block(vAt * 2.3).gar + 0.8 * block(vAt * 6.3).gar + 0.5 * block(vAt * 15.0).gar - 1.03;
    n = normalize(n + mix(0.55, 0.85, moss) * bent * smoothstep(12.0, 3.0, length(off)));
    // Leaves that fell, in every brown there is, some lying over others.
    for (int i = 0; i < 3; i++) {
        vec2 q = vAt.xy * (5.5 + 2.3 * float(i)) + 3.7 * float(i), cell = floor(q);
        vec3 h = vec3(hash2(cell), hash(cell + 3.3));
        vec2 d = turn(h.x * TAU) * (fract(q) - 0.3 - 0.4 * h.xy);
        d.y += 1.6 * d.x * d.x * (h.y - 0.5);
        float half_ = 0.10 * (1.0 - pow(abs(d.x) / 0.27, 1.7)), fallen = smoothstep(half_, half_ - 0.03, abs(d.y)) * step(abs(d.x), 0.27) * step(0.50, h.z) * step(0.0, vAt.z);
        vec3 dry = mix(vec3(0.050, 0.026, 0.012), mix(vec3(0.210, 0.110, 0.034), vec3(0.200, 0.160, 0.050), h.x), h.y * h.y);
        base = mix(base * (1.0 - 0.4 * smoothstep(half_ + 0.05, half_, abs(d.y)) * step(abs(d.x), 0.30) * step(0.50, h.z)), dry * (1.0 - 0.35 * smoothstep(0.012, 0.004, abs(d.y))), fallen);
        n = normalize(n + fallen * vec3(0.0, d.y * 5.0, 0.6));
    }
    // Under water it is darker, and brown.
    float deep = max(-vAt.z, 0.0);
    base *= mix(vec3(1.0), vec3(0.50, 0.42, 0.26), smoothstep(0.0, 0.22, deep));
    float open = open_at(vAt), sun = sun_at(vAt + vec3(0.0, 0.0, 0.05));
    vec3 light = base * SKYLIGHT * (sun * open * (0.4 + 0.6 * max(n.z, 0.0)) + 0.12 * open + 0.03);
    float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 5.0);
    float wet = mix(0.9, 0.25, moss) * smoothstep(-0.02, 0.03, vAt.z);
    light += around(reflect(dir, n), open) * (0.035 + 0.45 * graze) * wet * (0.2 + 0.8 * sun);
    oColor = vec4(shown(airy(light * 1.08, off)), 1.0);
}
