// The brook: clear, quick, and dimpled by the rain.
in vec3 vAt;

uniform float uRain;     // how hard it rains, up to 1

vec2 rings(vec2 p) {
    vec2 sum = vec2(0.0);
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        vec2 q = p * (2.6 + 0.9 * n) + 7.0 * n, cell = floor(q);
        float beat = uSecs * (0.75 + 0.2 * n) + 9.0 * hash(cell + n), age = fract(beat);
        vec2 h = hash2(cell + floor(beat) * 1.7), d = fract(q) - 0.3 - 0.4 * h;
        float r = length(d), ring = r - 0.42 * age;
        sum += d / max(r, 0.01) * sin(ring * 60.0) * exp(-ring * ring * 420.0) * (1.0 - age) * smoothstep(0.30, 0.22, r) * step(1.0 - 0.70 * uRain, h.x);
    }
    return sum;
}

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec2 p = vAt.xy;
    vec2 heave = block(vec3(p * vec2(0.42, 0.22) + vec2(0.0, 0.055) * uSecs, 0.03 * uSecs)).ga - 0.45;
    heave += 0.5 * (block(vec3(p * vec2(1.3, 0.8) + vec2(0.02, 0.13) * uSecs, 0.05 * uSecs)).ga - 0.45);
    vec2 lean = heave * 0.16 + rings(p) * 0.20 * smoothstep(14.0, 4.0, far);
    vec3 n = normalize(vec3(lean, 1.0));
    float graze = 0.03 + 0.97 * pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 5.0);
    vec2 at = gl_FragCoord.xy / uSize + lean * vec2(0.10, 0.16);
    vec3 c = textureLod(uPlateA, clamp(at, 0.002, 0.998), 0.0).rgb;
    c = pow(c, vec3(2.2));
    vec3 h = normalize(LIGHT - dir);
    vec3 light = c * graze * 1.2 + vec3(1.2, 1.45, 1.3) * pow(max(dot(n, h), 0.0), 240.0) * 0.8 * open_at(vAt);
    // Brown where it is deep; the bed shows through the rest.
    float cover = clamp(graze * 1.1 + 0.30, 0.0, 1.0);
    vec3 tea = vec3(0.012, 0.026, 0.016);
    light = pow(max(light / cover + tea, 0.0), vec3(1.0 / 2.2));
    oColor = vec4(light * cover, cover);
}
