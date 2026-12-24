// The woods as they live: mist that drifts, light through the trees, and
// snow that comes down softly at every distance.
const vec3 SUN = vec3(0.330, 0.915, 0.205);

vec3 heaven(vec3 dir) {
    float toward = max(dot(dir, SUN), 0.0);
    vec3 c = mix(vec3(0.52, 0.58, 0.72), vec3(0.20, 0.34, 0.62), smoothstep(0.0, 0.55, dir.z));
    return c + vec3(0.95, 0.62, 0.38) * (0.36 * pow(toward, 14.0) + 1.4 * pow(toward, 90.0)) + vec3(9.0, 6.6, 4.0) * smoothstep(0.99930, 0.99965, toward);
}

vec4 flakes(vec3 dir, float far) {
    vec4 sum = vec4(0.0);
    for (int i = 0; i < 15; i++) {
        float n = float(i), off = 0.55 * pow(1.27, n);
        if (off > far) break;
        vec2 q = vec2(dir.x, dir.z) / dir.y * off;
        // The air is never quite still.
        float wind = 0.10 * uSecs + 0.30 * sin(uSecs * 0.21 + 0.5 * n) + 0.16 * sin(uSecs * 0.47 + q.y * 1.4 + n);
        q += vec2(wind, uSecs * (0.36 + 0.05 * sin(n * 2.3)));
        float size = 0.20 + 0.085 * off;
        q = q / size + n * vec2(3.7, 9.1);
        vec2 cell = floor(q), h = hash2(cell + 13.0 * n);
        if (hash(cell + 5.0 * n + 2.0) < 0.36) continue;
        vec2 at = fract(q) - 0.26 - 0.48 * h;
        at += 0.10 * vec2(sin(uSecs * (0.6 + h.x) + 30.0 * h.y), cos(uSecs * (0.5 + h.y) + 20.0 * h.x));
        // Near ones are out of focus, far ones are but a point.
        float pixel = off * 2.0 * length(uUp) / uSize.y;
        float r = (0.0052 + 0.0042 * h.x + 0.011 / off * 0.75 + pixel * 0.6) / size;
        float soft = clamp(0.24 / off + 0.35, 0.2, 0.95);
        float in_ = smoothstep(r, r * (1.0 - soft), length(at));
        float some = in_ * clamp(0.85 - 0.33 / off, 0.16, 0.85) * exp(-off / 42.0);
        sum.rgb += some * (1.0 - sum.a);
        sum.a += some * (1.0 - sum.a);
    }
    return sum;
}

void main() {
    vec2 at = on_plate();
    vec3 dir = normalize(vDir);
    vec4 sky = texture(uPlateA, at), sun = texture(uPlateB, at);
    float open = sun.a, far = sky.a;
    // The sun comes and goes as thin clouds pass.
    float bright = 0.55 + 0.75 * block(vec3(uSecs * 0.006, 0.4, 0.2)).b;
    vec3 light = sky.rgb + sun.rgb * bright;
    float toward = max(dot(dir, SUN), 0.0);
    vec3 haze = mix(vec3(0.22, 0.325, 0.54), vec3(1.05, 0.86, 0.70), 0.75 * pow(toward, 26.0) * bright);
    vec3 there = uEye + dir * min(far, 60.0);
    float mist = 1.0 + 1.1 * (block(vec3(there.xy * 0.022 + vec2(0.006, 0.002) * uSecs, 0.004 * uSecs)).b - 0.5) * exp(-max(there.z, 0.0) * 0.18);
    float gone = 1.0 - exp(-pow(far / 52.0, 1.6) * mist);
    light = mix(light, haze, gone * (1.0 - open));
    light += mix(heaven(dir), haze, 0.30) * open;
    // Shafts of light between the trees: how much of the way to the sun is
    // clear of them.
    vec2 to = vec2(dot(SUN, uRight) / dot(uRight, uRight), dot(SUN, uUp) / dot(uUp, uUp)) / dot(SUN, uAhead);
    vec2 sun_at = 0.5 + 0.5 * to * uFit;
    float shafts = 0.0, start = hash(gl_FragCoord.xy);
    for (int i = 0; i < 22; i++) {
        vec2 q = mix(at, sun_at, (float(i) + start) / 22.0 * 0.92);
        shafts += textureLod(uPlateB, q, 0.0).a;
    }
    shafts = pow(shafts / 22.0, 1.4) * pow(toward, 11.0) * bright;
    light += vec3(1.0, 0.76, 0.52) * shafts * 0.30 * (0.75 + 0.5 * block(vec3(dir.xz * 1.4 + 0.01 * uSecs, 0.3)).b);
    vec4 snow = flakes(dir, far);
    vec3 lit = mix(vec3(0.80, 0.86, 0.98), vec3(1.65, 1.25, 0.90), 0.75 * pow(toward, 6.0) * bright);
    light = mix(light, lit, snow.a);
    oColor = vec4(shown(light), 1.0);
}
