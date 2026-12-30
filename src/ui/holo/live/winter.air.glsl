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

// How much of the sun gets past the wood to a place, and how much of it still does a hand
// deep in snow. Its shadows are softer the further off what throws them is, and
// never harder than `least`, in meters. So many
// `looks` it takes: few will do among needles, and on bare snow they show.
vec2 past_wood(vec3 p, float least, int looks) {
    vec3 s = from_sun(p + SUN * 0.035);
    vec2 rim = abs(s.xy - 0.5);
    float in_ = smoothstep(0.495, 0.45, max(rim.x, rim.y));
    if (in_ == 0.0) return vec2(0.55);
    // Turned a little from point to point, or the edge of each look shows.
    float start = 0.7 + 0.40 * hashed(gl_FragCoord.xy), gap = 0.0, some = 0.0;
    for (int i = 0; i < 4; i++) {
        float a = start + float(i) * 2.4, r = 0.03 + 0.073 * float(i);
        float d = (kept(s.xy + r * vec2(cos(a), sin(a)) / uShaded.zw) - s.z) * 100.0;
        if (d > 0.0) { gap += d; some += 1.0; }
    }
    float wide = least + (some > 0.0 ? 0.015 * gap / some : 0.0);
    vec2 sum = vec2(0.0);
    for (int i = 0; i < looks; i++) {
        float n = float(i), a = start + n * 2.39996, r = wide * sqrt((n + 0.5) / float(looks));
        float d = (kept(s.xy + r * vec2(cos(a), sin(a)) / uShaded.zw) - s.z) * 100.0;
        sum += 1.0 - smoothstep(vec2(0.0), vec2(0.05, 0.20), vec2(d));
    }
    return mix(vec2(0.55), sum / float(looks), in_);
}

// The same past the wood and the birds in it.
vec2 sun_at(vec3 p, float least, int looks) {
    return past_wood(p, least, looks) * past_birds(p, 0.004, 6.2831853 * hashed(gl_FragCoord.xy));
}

// What a level white place gets of the sun.
const vec3 SUNLIGHT = SUNBEAM / 3.14159265;

// What comes from all around to a place that faces `n`: the sky from above,
// the woods from the side, and what the snow throws back from below.
vec3 around(vec3 n) {
    vec3 side_ = haze(normalize(vec3(n.xy + 1e-4, 0.0)), uBright) * 0.45;
    vec3 c = mix(side_, vec3(0.180, 0.270, 0.520), smoothstep(-0.35, 1.0, n.z));
    return mix(c, vec3(0.200, 0.245, 0.350), smoothstep(0.10, -0.90, n.z));
}

vec3 airy(vec3 light, vec3 off) {
    float far = length(off);
    return through_air(light, off / far, far, uEye.z + off.z, uBright);
}

// From light to a picture, as ultra/finish.frag takes it of the fine wood.
vec3 filmed(vec3 c) {
    vec2 q = gl_FragCoord.xy / uSize - 0.5;
    c *= 1.0 - 0.38 * dot(q, q);
    c = max(mix(vec3(dot(c, vec3(0.25, 0.60, 0.15))), c, 1.08), 0.0) * 0.95;
    c = mat3(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777) * c;
    c = (c * (c + 0.0245786) - 0.000090537) / (c * (0.983729 * c + 0.4329510) + 0.238081);
    c = mat3(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602) * c;
    c = clamp(c, 0.0, 1.0);
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.10);
    return pow(c, vec3(1.0 / 2.2));
}

// Snow, lit: `n` faces out of it, `open` is how much of the sky it sees and
// `sun` how much of the sun; `through` lets some of that through. Light goes
// in and comes out beside where it went in, red the least far.
vec3 snowy(vec3 n, vec3 dir, float open, float sun, float through) {
    const vec3 WHITE = vec3(0.89, 0.915, 0.945), IN = vec3(0.16, 0.22, 0.30);
    float to = dot(n, SUN);
    vec3 light = SUNLIGHT * uBright * sun * WHITE * mix(max((vec3(to) + IN) / (vec3(1.0) + IN), 0.0), vec3(max(to, 0.0)), 0.35);
    light += SUNLIGHT * uBright * through * vec3(0.30, 0.27, 0.25) * (0.08 + 0.50 * max(-to, 0.0));
    // Flat on, against the sun, every crystal throws it ahead.
    float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 3.0);
    light += SUNLIGHT * uBright * sun * graze * pow(max(dot(dir, SUN), 0.0), 3.0) * max(to + 0.15, 0.0) * 0.85;
    // What goes from snow to snow in a hollow keeps its blue.
    return light + around(n) * (0.25 + 0.75 * open) * WHITE * mix(vec3(0.46, 0.56, 0.72), vec3(1.0), open);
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
    return sum * (SUNLIGHT * sun * uBright * 0.75 + vec3(0.10, 0.17, 0.34)) * exp(-far * 0.085);
}
