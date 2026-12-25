uniform highp sampler2D uShade;
uniform float uBright;   // how much of the sun thin clouds let through

// The noise, as blurred as it is small there.
vec4 grain(vec3 p) {
    return texture(uBlock, p);
}

float kept(vec2 at) {
    vec2 h = textureLod(uShade, at, 0.0).rg;
    return (h.r * 65280.0 + h.g * 255.0) / 65535.0;
}

// How much of the sun reaches a place, and how much of it still does a hand
// deep in snow. Its shadows are softer the further off what throws them is, and
// never harder than `least`, in meters.
vec2 sun_at(vec3 p, float least) {
    vec3 s = from_sun(p + SUN * 0.035);
    vec2 rim = abs(s.xy - 0.5);
    float in_ = smoothstep(0.495, 0.45, max(rim.x, rim.y));
    if (in_ == 0.0) return vec2(0.55);
    float start = block(p * 0.9).b * 9.0, gap = 0.0, some = 0.0;
    for (int i = 0; i < 5; i++) {
        float a = start + float(i) * 2.4, r = 0.03 + 0.055 * float(i);
        float d = (kept(s.xy + r * vec2(cos(a), sin(a)) / uShaded.zw) - s.z) * 100.0;
        if (d > 0.0) { gap += d; some += 1.0; }
    }
    float wide = least + (some > 0.0 ? 0.011 * gap / some : 0.0);
    vec2 sum = vec2(0.0);
    for (int i = 0; i < 12; i++) {
        float n = float(i), a = start + n * 2.39996, r = wide * sqrt((n + 0.5) / 12.0);
        float d = (kept(s.xy + r * vec2(cos(a), sin(a)) / uShaded.zw) - s.z) * 100.0;
        sum += 1.0 - smoothstep(vec2(0.0), vec2(0.05, 0.20), vec2(d));
    }
    return mix(vec2(0.55), sum / 12.0, in_);
}

// The color of the air that way.
vec3 haze(vec3 dir) {
    float toward = max(dot(dir, SUN), 0.0), low = exp(-max(dir.z, 0.0) * 3.2);
    vec3 cold = mix(vec3(0.060, 0.170, 0.520), vec3(0.165, 0.290, 0.600), low);
    vec3 warm = vec3(0.78, 0.42, 0.265);
    return mix(cold, warm, clamp(0.66 * pow(toward, 12.0) + 0.26 * pow(toward, 3.0) * low, 0.0, 1.0) * uBright)
        + vec3(1.0, 0.60, 0.40) * 0.42 * pow(toward, 48.0) * uBright;
}

vec3 airy(vec3 light, vec3 off) {
    float far = length(off);
    vec3 dir = off / far, there = uEye + off;
    // It lies in the hollows, and drifts.
    float drift = 0.72 + 0.62 * block(vec3(there.xy * 0.021 + vec2(0.005, 0.002) * uSecs, 0.003 * uSecs)).b + 0.55 * exp(-max(there.z, 0.0) * 0.45);
    return mix(light, haze(dir), 1.0 - exp(-pow(far / 52.0, 1.6) * drift));
}

// Snow, lit: `n` faces out of it, `open` is how much of the sky it sees and
// `sun` how much of the sun; `thin` lets some of that through.
vec3 snowy(vec3 n, vec3 dir, float open, float sun, float through) {
    float faces_ = dot(n, SUN);
    vec3 light = SUNLIGHT * uBright * (sun * (0.90 * max(faces_, 0.0) + 0.10) + through * vec3(0.36, 0.25, 0.20) * (0.35 + 0.65 * max(-faces_, 0.0)));
    light += SKYLIGHT * open * (0.62 + 0.38 * n.z);
    // Light that went from snow to snow keeps little but its blue.
    light += vec3(0.045, 0.080, 0.170) * (1.0 - 0.6 * open);
    return light * vec3(0.90, 0.93, 0.97);
}

// The faces of single crystals, which flash when they lie just so.
vec3 crystals(vec3 p, vec3 dir, float far, float sun) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 2; i++) {
        float size = (i == 0 ? 0.011 : 0.024) * max(1.0, floor(far / 3.0));
        vec2 q = (p.xy + p.z * vec2(0.37, 0.61)) / size + 11.0 * float(i), cell = floor(q);
        vec2 h = hash2(cell);
        float lies_ = pow(0.5 + 0.5 * sin(60.0 * h.x + 30.0 * dot(dir, vec3(h, 1.0 - h.x)) + uSecs * (0.35 + h.y)), 22.0);
        float d = length(fract(q) - 0.5);
        sum += smoothstep(0.42, 0.10, d) * lies_ * step(0.90, hash(cell + 7.7));
    }
    return sum * (SUNLIGHT * sun * uBright * 0.75 + SKYLIGHT * 0.45) * exp(-far * 0.085);
}
