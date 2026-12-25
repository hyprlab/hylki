// What is between the eye and the trees: light that falls in between them,
// and snow that comes down softly at every distance.
uniform highp sampler2D uFar;

// How far off the next thing is. That picture is a small one, in which a
// thin twig is too wide: the furthest of the points around is the right one.
float far_at() {
    vec2 one = 1.0 / vec2(textureSize(uFar, 0));
    float most = 0.0;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 h = textureLod(uFar, gl_FragCoord.xy / uSize + vec2(i, j) * one, 0.0).rg;
        float z = (h.r * 65280.0 + h.g * 255.0) / 65535.0 * 150.0;
        most = max(most, z < 0.01 ? 1e4 : z);
    }
    return most;
}

float lit(vec3 p) {
    vec3 s = from_sun(p);
    if (any(greaterThan(abs(s.xy - 0.5), vec2(0.495)))) return 0.5;
    return 1.0 - smoothstep(0.0, 0.3, (kept(s.xy) - s.z) * 100.0);
}

vec4 flakes(vec3 dir, float far) {
    vec4 sum = vec4(0.0);
    float toward = max(dot(dir, SUN), 0.0);
    vec3 cold = mix(vec3(0.42, 0.55, 0.82), haze(dir), 0.35), warm = vec3(1.70, 1.10, 0.62) * uBright * (0.45 + 1.1 * pow(toward, 5.0));
    for (int i = 0; i < 17; i++) {
        float n = float(i), off = 1.15 * pow(1.225, n);
        if (off * 1.02 > far) break;
        vec2 q = vec2(dir.x, dir.z) / dir.y * off;
        vec3 there = uEye + dir / dir.y * off;
        // The air is never quite still.
        float wind = 0.07 * uSecs + 0.34 * sin(uSecs * 0.17 + 0.5 * n) + 0.13 * sin(uSecs * 0.39 + q.y * 1.1 + n);
        q += vec2(wind, uSecs * (0.30 + 0.07 * sin(n * 2.3)));
        float size = 0.16 + 0.058 * off;
        q = q / size + n * vec2(3.7, 9.1);
        vec2 cell = floor(q), h = hash2(cell + 13.0 * n);
        if (hash(cell + 5.0 * n + 2.0) < 0.30) continue;
        vec2 at = fract(q) - 0.26 - 0.48 * h;
        at += 0.10 * vec2(sin(uSecs * (0.6 + h.x) + 30.0 * h.y), cos(uSecs * (0.5 + h.y) + 20.0 * h.x));
        // Near ones are out of focus, far ones are but a point.
        float pixel = off * 2.0 * length(uUp) / uSize.y, blur = 0.0050 * abs(1.0 - off / 5.0) * min(1.0, 2.4 / off);
        float own = 0.0030 + 0.0042 * h.x * h.x, r = own + blur + pixel * 0.55;
        // They are flocks of crystals, and no two alike.
        float round_ = 1.0 + smoothstep(9.0, 2.0, r / pixel) * ( 0.12 * sin(3.0 * atan(at.y, at.x) + 30.0 * h.y) + 0.07 * sin(5.0 * atan(at.y, at.x) + 50.0 * h.x));
        float d = length(at) * size / round_, soft = clamp(0.35 + 0.45 * pixel / r, 0.35, 0.85);
        float some = smoothstep(r, r * (1.0 - soft), d) * clamp(own * own / (r * r) * 2.6, 0.10, 0.92) * exp(-off / 40.0);
        if (some < 0.003) continue;
        vec3 light = cold + warm * (off < 0.5 ? 0.5 : lit(there));
        sum.rgb += some * light * (1.0 - sum.a);
        sum.a += some * (1.0 - sum.a);
    }
    return sum;
}

// Now and then a bough lets go of its load, which comes down as a veil.
uniform vec4 uSheds;     // from where, and since when, in seconds

float powder(vec3 dir, float far) {
    float off = uSheds.y - uEye.y, since = uSheds.w;
    if (since > 6.0 || off / dir.y > far + 0.6) return 0.0;
    vec3 p = uEye + dir / dir.y * off;
    float x = p.x - uSheds.x + 0.03 * since * since, z = uSheds.z - p.z;
    // The lumps are ahead, and dust stays behind in the air.
    float head = 1.0 * since + 0.45 * since * since, tail = 0.11 * since * since;
    float in_ = smoothstep(head, head * 0.75 - 0.05, z) * smoothstep(tail - 0.25, tail + 0.35, z);
    float wide = 0.16 + 0.10 * since + 0.10 * z;
    vec2 q = vec2(x + 0.05 * sin(z * 5.0 + since * 2.0), z - 0.6 * since);
    float veil = 0.55 * block(vec3(q * vec2(0.9, 0.5), 0.3 + 0.06 * since)).g + 0.45 * block(vec3(q * vec2(2.7, 1.7), 0.6 + 0.1 * since)).g;
    // Seen close it is all grains.
    float grains = 0.45 + 1.1 * smoothstep(0.38, 0.62, block(vec3(x * 6.0, (z - 0.9 * since) * 4.5, 0.2 + 0.2 * since)).g);
    return in_ * exp(-x * x / (wide * wide)) * smoothstep(0.24, 0.66, veil) * grains * 0.62 * smoothstep(6.0, 2.0, since) * smoothstep(0.0, 0.15, since);
}

void main() {
    vec3 dir = normalize(vDir);
    float far = far_at(), toward = max(dot(dir, SUN), 0.0);
    // How much of the way is in the sun, which fine snow in the air shows.
    float way = min(far, 46.0), start = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))), sum = 0.0;
    for (int i = 0; i < 20; i++) {
        float t = (float(i) + start) / 20.0;
        vec3 p = uEye + dir * way * t;
        sum += lit(p) * (0.65 + 0.7 * block(vec3(p.xy * 0.05 + vec2(0.012, 0.004) * uSecs, p.z * 0.09)).b);
    }
    float shine = sum / 20.0 * (1.0 - exp(-way / 24.0)) * (0.10 + 0.55 * pow(toward, 5.0) + 0.55 * pow(toward, 24.0)) * uBright;
    vec4 snow = flakes(dir, far);
    float dust = 0.95 * powder(dir, far) * (1.0 - snow.a);
    if (dust > 0.0) {
        vec3 p = uEye + dir / dir.y * (uSheds.y - uEye.y);
        snow += dust * vec4(vec3(0.62, 0.78, 1.10) + SUNLIGHT * 0.50 * uBright * lit(p), 1.0);
    }
    // Reckoned apart from what is behind it, so it is laid over that.
    vec3 glow = vec3(1.0, 0.47, 0.27) * shine * 0.33;
    vec3 over = mix(shown(glow) * 0.62, shown(snow.a > 0.0 ? snow.rgb / snow.a : vec3(0.0)), snow.a);
    float hides = snow.a + (1.0 - snow.a) * dot(glow, vec3(0.30));
    oColor = vec4(over, clamp(hides, 0.0, 1.0));
}
