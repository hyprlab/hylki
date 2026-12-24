// The ground: moss, wet earth and what has fallen on it.
in vec3 vAt;
in vec3 vFaces;
uniform float uDown;

void main() {
    if (uDown < 0.0 && vAt.z < 0.0) discard;
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    float fine = block(vAt * 1.6).g, broad = block(vAt * 0.23).b;
    n = normalize(n + 0.7 * vec3(block(vAt * 2.3).ga - 0.45, 0.0));
    vec3 base = mix(vec3(0.030, 0.021, 0.013), vec3(0.105, 0.074, 0.044), fine);
    float moss = smoothstep(0.02, 0.30, vAt.z) * smoothstep(0.30, 0.62, broad + 0.35 * (fine - 0.4));
    base = mix(base, mix(vec3(0.026, 0.080, 0.012), vec3(0.120, 0.235, 0.030), fine), moss * 0.9);
    // Leaves that fell, brown and gold.
    vec2 q = vAt.xy * 7.0, cell = floor(q);
    vec3 h = vec3(hash2(cell), hash(cell + 3.3));
    vec2 d = turn(h.x * TAU) * (fract(q) - 0.3 - 0.4 * h.xy);
    float fallen = smoothstep(0.26, 0.22, length(d * vec2(1.0, 2.4))) * step(0.52, h.z);
    base = mix(base, mix(vec3(0.120, 0.055, 0.020), vec3(0.310, 0.190, 0.050), h.y), fallen * step(0.0, vAt.z));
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
