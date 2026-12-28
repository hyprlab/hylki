// What all of it is of: blades with their ribs, petals with their veins, the
// ground, the slopes too far off for plants, and the mountains. Reckoned once
// for each point of the picture, from what first.frag left there.
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uFolded;
uniform highp sampler2D uPlace;
uniform highp sampler2D uPlaces;
uniform highp sampler2D uField;    // how rank, which green, how dry, how sunny
uniform highp sampler2D uDrifts;   // what flowers
uniform vec3 uLies;                // where those begin, and how far they go
uniform highp sampler2DArray uWings;
ON(0) out vec4 oBase;    // the color, and how much light goes through it
ON(1) out vec4 oFaces;   // the way it faces, how it shines, and how open it lies

vec2 folded(vec3 n) {
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    return n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.y < 0.0 ? -1.0 : 1.0);
}

vec4 fielded(highp sampler2D of, vec2 p) {
    vec2 at = (p - uLies.xy) / uLies.z * vec2(textureSize(of, 0)) - 0.5, low = floor(at), f = at - low;
    ivec2 i = ivec2(low), most = textureSize(of, 0) - 1;
    #define AT(x, y) texelFetch(of, clamp(i + ivec2(x, y), ivec2(0), most), 0)
    return mix(mix(AT(0, 0), AT(1, 0), f.x), mix(AT(0, 1), AT(1, 1), f.x), f.y);
}

struct Coat { vec3 base; vec3 n; float gloss, open, through; };

// The ground under the grass, and the grass itself where it is too far off to
// be drawn.
Coat ground(vec3 p, vec3 n, vec3 dir, float far) {
    vec4 field = fielded(uField, p.xy), drift = fielded(uDrifts, p.xy);
    vec4 a = noise_(p / 0.9, 0.9), f = noise_(p / 2.7 + 0.6, 2.7), b = noise_(p / 0.21 + 0.4, 0.21), c = noise_(p / 5.3, 5.3), d = noise_(p / 23.0, 23.0), e = noise_(p / 71.0 + 0.2, 71.0);
    // Earth, old blades, moss.
    vec3 earth = mix(DARK[SOIL], PALE[SOIL], 0.6 * b.g + 0.4 * a.g);
    earth = mix(earth, DEAD * 0.55, 0.60 * smoothstep(0.42, 0.62, a.a));
    earth = mix(earth, vec3(0.040, 0.075, 0.014), 0.65 * smoothstep(0.42, 0.62, a.b));
    // Tufts, each of its own green, one before the other.
    float tuft = mix(mix(a.g, 0.65 * f.g + 0.35 * c.g, smoothstep(24.0, 70.0, far)), 0.30 * f.g + 0.40 * c.g + 0.30 * d.g, smoothstep(180.0, 420.0, far));
    float out_ = smoothstep(170.0, 420.0, max(abs(p.x), p.y - 60.0));
    vec3 grass = grassy(clamp(0.5 + 1.1 * (tuft - 0.5), 0.0, 1.0), clamp(mix(field.g, 0.30 + 0.6 * (e.b - 0.5) + 0.4 * (d.a - 0.5), out_) - 0.10 + 0.5 * (c.a - 0.5) + 0.3 * (f.a - 0.5), 0.0, 1.0));
    float dry = clamp(mix(0.06 + 0.16 * field.r + 0.18 * field.b, 0.05 + 0.10 * smoothstep(0.5, 0.75, d.b), out_), 0.0, 0.6);
    // What the blades that are drawn have over it: light goes through them.
    grass = mix(grass, DEAD * vec3(0.90, 0.95, 0.80), 0.45 * dry) * vec3(0.93, 1.05, 0.78);
    drift = mix(drift, smoothstep(0.46, 0.66, vec4(d.b, e.a, 0.7 * e.g + 0.2, d.a)) * vec4(0.5, 0.30, 0.15, 0.2), out_);
    vec4 much = drift * smoothstep(vec4(0.36), vec4(0.70), vec4(c.b, c.a, a.b, b.a)) * vec4(0.09, 0.030, 0.05, 0.06);
    grass = mix(mix(mix(mix(grass, PALE[DAISY], much.x), PALE[BUTTERCUP], much.y), PALE[POPPY], much.z), PALE[SAGE], much.w);
    float grown = smoothstep(24.0, 90.0, far);
    Coat t;
    t.base = mix(earth, grass, grown);
    // Between the tufts it is dark, the more so the steeper one looks down.
    t.open = mix(0.30, mix(0.52, 1.0, smoothstep(0.22, 0.72, tuft)), grown);
    vec3 rough_ = mix(vec3(0.8 * (b.ga - 0.47) + 0.7 * (a.ga - 0.47), 0.0), vec3(0.80 * (f.ga - 0.47) + 0.50 * (c.ga - 0.47) + 0.40 * (d.ga - 0.47), 0.0), grown);
    t.n = normalize(n + rough_);
    t.gloss = 0.0;
    t.through = 0.55 * grown;
    return t;
}

// Miles off: grass on the hills, then bare rock and what is left of the
// winter's snow.
Coat range(int kind, vec3 p, vec3 n, float hollow, float wear) {
    const float TALL = 0.62;
    float z = (p.z + 45.0) / TALL;
    vec4 wide = noise_(p / 830.0, 830.0), mid = noise_(p / 270.0, 270.0), fine = noise_(p / 91.0, 91.0);
    Coat t = Coat(vec3(0.0), n, 0.0, 1.0, 0.0);
    if (kind == HILL) {
        vec3 a = mix(vec3(0.062, 0.128, 0.022), vec3(0.150, 0.190, 0.045), clamp(0.6 * wide.b + 0.7 * (mid.a - 0.2), 0.0, 1.0));
        // Hay that has been cut, and wet hollows.
        a = mix(a, vec3(0.235, 0.230, 0.090), 0.65 * smoothstep(0.55, 0.62, mid.b));
        a = mix(a, vec3(0.034, 0.080, 0.020), 0.70 * smoothstep(0.54, 0.64, fine.b + 0.3 * (wide.a - 0.5)));
        t.base = a * (0.72 + 0.56 * fine.g);
        t.n = normalize(n + 0.34 * vec3(mid.ga - 0.48, 0.0) + 0.26 * vec3(fine.ga - 0.48, 0.0));
        t.through = 0.35;
        return t;
    }
    // Gullies too fine for the mesh run down its faces.
    vec4 runs = noise_(vec3(p.xy / 74.0, z / 420.0), 74.0), thin = noise_(vec3(p.xy / 31.0, z / 190.0), 31.0), crack = noise_(vec3(p.xy / 17.0, z / 60.0), 17.0);
    vec3 rough_ = vec3(0.62 * (runs.ga - 0.47) + 0.52 * (thin.ga - 0.47) + 0.40 * (mid.ga - 0.47) + 0.40 * (crack.ga - 0.47), 0.0);
    // As steep as it was when it was worn.
    vec3 steep = normalize(vec3(n.xy, n.z * TALL));
    t.n = normalize(n + rough_);
    float layers = 0.5 + 0.5 * sin(z / 15.0 + 9.0 * wide.b + 2.4 * mid.g + 1.5 * runs.g);
    vec3 rock = mix(DARK[RANGE], PALE[RANGE], clamp(0.34 * thin.g + 0.24 * runs.g + 0.26 * layers + 0.24 * crack.g + 0.35 * (wear - 0.5), 0.0, 1.0));
    rock *= mix(vec3(0.92, 0.97, 1.08), vec3(1.16, 1.0, 0.84), smoothstep(0.35, 0.65, wide.a));
    vec3 alp = mix(vec3(0.062, 0.098, 0.026), vec3(0.150, 0.150, 0.056), wide.a);
    float ragged = 210.0 * (wide.g - 0.45) + 150.0 * (mid.g - 0.45);
    t.base = mix(rock, alp, smoothstep(0.52, 0.74, normalize(steep + rough_).z + 0.35 * (0.5 - wear)) * (1.0 - smoothstep(430.0, 760.0, z + ragged)));
    // Rubble lies at the foot of the walls.
    t.base = mix(t.base, vec3(0.285, 0.270, 0.250) * (0.8 + 0.4 * crack.g), 0.7 * smoothstep(0.60, 0.30, wear) * smoothstep(0.80, 0.66, steep.z) * smoothstep(300.0, 600.0, z));
    float snow = smoothstep(720.0, 960.0, z + 0.7 * ragged + 660.0 * (hollow - 0.5)) * smoothstep(0.47, 0.56, steep.z + 0.58 * (hollow - 0.5) + 0.24 * (runs.g - 0.47) + 0.16 * (thin.g - 0.47) + 0.10 * (crack.g - 0.47) + 0.00018 * (z - 900.0));
    t.base = mix(t.base, vec3(0.84, 0.88, 0.94), snow);
    t.n = normalize(mix(t.n, n + 0.35 * rough_, snow));
    t.open = mix(1.0, 0.36, smoothstep(0.25, 0.95, hollow)) * (0.75 + 0.35 * runs.g);
    return t;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vec4 tint = texelFetch(uBase, at, 0), kept = texelFetch(uFaces, at, 0);
    vec3 p = place.xyz, off = p - uEye, n = unfold(texelFetch(uFolded, at, 0).zw);
    float far = length(off);
    vec3 dir = off / far;
    int kind = int(tint.x);
    // Many pictures make one: each may be finer than its own points.
    gPixel = 0.60 * far / uSize.y;
    float which = clamp((fract(tint.x) - 0.02) / 0.94, 0.0, 1.0), v = tint.y, t = clamp(tint.w, 0.0, 1.0);
    Coat c = Coat(vec3(0.0), n, 0.0, tint.z, 0.0);
    if (kind == SOIL) {
        c = ground(p, n, dir, far);
    } else if (kind == RANGE || kind == HILL) {
        c = range(kind, p, n, tint.y, tint.z);
    } else if (kind >= WING) {
        // Which layer, then where on it.
        if (kind == WING) {
            float layer = floor(which * 31.0 + 0.5);
            vec4 scale = textureLod(uWings, vec3(tint.yz, layer), clamp(log2(gPixel * 256.0 / 0.050), 0.0, 6.0));
            c = Coat(scale.rgb * scale.rgb, n, 0.08, 1.0, 0.50);
        } else {
            c = Coat(mix(DARK[BODY], PALE[BODY], tint.y), n, 0.15, 1.0, 0.0);
        }
    } else {
        ivec2 where_ = ivec2(kept.xy + 0.5) * ivec2(1, 2);
        vec4 is = texelFetch(uPlaces, where_, 0), how = texelFetch(uPlaces, where_ + ivec2(0, 1), 0);
        float hue = clamp(how.y / 9.0, 0.0, 1.0), own = fract(which * 17.3 + how.y * 5.1), third = fract(which * 41.7 + how.y * 2.3);
        // Its ribs or veins, where they are wide enough to be seen.
        float half_ = kept.w, seen = kept.w > 0.0 ? smoothstep(2.2, 0.7, gPixel * 9.0 / max(half_, 1e-5)) : 0.0;
        mat3 f = framed(n);
        vec3 across = f[0] * cos(kept.z) + f[1] * sin(kept.z);
        vec3 base = mix(DARK[kind], PALE[kind], which);
        if (kind == BLADE) {
            bool dead = which > 0.915;
            base = dead ? DEAD * (0.55 + 0.75 * own) * mix(vec3(1.0), vec3(1.05, 0.86, 0.66), third) : grassy(which / 0.90, clamp(hue + 0.30 * (own - 0.5), 0.0, 1.0));
            // Pale at its foot, and some have a dry tip.
            base = mix(base * vec3(1.35, 1.12, 1.10), base, smoothstep(0.0, 0.30, t));
            if (!dead) base = mix(base, DEAD * 0.9, smoothstep(0.80, 0.98, t + 0.35 * (own - 0.62)) * step(0.45, own) * 0.8);
            float rib = abs(fract(abs(v) * 3.0) - 0.5) * 2.0;
            base *= 1.0 + 0.24 * seen * (rib - 0.5);
            base = mix(base, base * 1.35 + 0.006, seen * smoothstep(0.16, 0.0, abs(v)));
            c = Coat(base, normalize(n + across * v * 0.25), dead ? 0.20 : 0.42, tint.z, dead ? 0.55 : 0.90);
        } else if (kind == LEAF) {
            base *= mix(vec3(0.82, 0.94, 1.25), vec3(1.25, 1.05, 0.72), hue);
            float s = fract((t - 0.30 * abs(v)) * 7.0), vein = smoothstep(0.16, 0.0, abs(s - 0.5)) * seen;
            base = mix(base, base * 1.5 + 0.010, 0.45 * max(vein, smoothstep(0.12, 0.02, abs(v)) * seen));
            // Most of the clover has a pale mark on its leaves.
            base = mix(base, base * 1.55 + 0.012, 0.5 * smoothstep(0.10, 0.03, abs(t - 0.50 + 0.22 * abs(v))) * step(own, 0.6));
            base = mix(base, DEAD * 0.8, smoothstep(0.90, 1.0, third) * smoothstep(0.3, 1.0, t));
            c = Coat(base, normalize(n + across * v * 0.20), 0.38, tint.z, 0.75);
        } else if (kind == STEM) {
            base = mix(base, vec3(0.150, 0.060, 0.034), 0.45 * step(0.62, which) * smoothstep(0.9, 0.2, t));
            c = Coat(base, n, 0.22, tint.z, 0.30);
        } else if (kind == STRAW) {
            base = mix(mix(grassy(0.7, hue), PALE[STRAW], 0.35 + 0.50 * which), PALE[STRAW], 0.65 * t);
            c = Coat(base, n, 0.25, tint.z, 0.45);
        } else if (kind == SEED) {
            base = mix(mix(DARK[SEED], PALE[SEED], 0.35 + 0.65 * own), vec3(0.330, 0.165, 0.180), 0.50 * smoothstep(0.45, 0.9, which));
            base = mix(base, base * vec3(0.80, 1.05, 0.62), 0.6 * step(which, 0.22));
            c = Coat(base * mix(0.75, 1.20, t), n, 0.20, tint.z, 0.62);
        } else if (kind == DAISY) {
            base *= 1.0 - 0.10 * seen * smoothstep(0.5, 0.0, abs(abs(v) - 0.42));
            base = mix(base * vec3(0.90, 0.92, 0.76), base, smoothstep(0.0, 0.30, t));
            c = Coat(base, normalize(n + across * sin(v * 5.0) * 0.16 * seen), 0.10, tint.z, 0.62);
        } else if (kind == BUTTERCUP) {
            base = mix(base * vec3(0.86, 0.62, 0.6), base, smoothstep(0.02, 0.40, t));
            base *= 1.0 - 0.16 * seen * smoothstep(0.35, 0.0, abs(fract(v * 4.0) - 0.5)) * smoothstep(0.8, 0.2, t);
            c = Coat(base, n, 0.85, tint.z, 0.50);
        } else if (kind == POPPY) {
            // Creased like paper that was folded up, thin as it is.
            vec4 fold = noise_(vec3(v * 1.7 + own * 9.0, t * 0.55, own), 0.022), fan = noise_(vec3(v * 3.4 + own * 5.0, t * 0.20, third), 0.012);
            base *= mix(0.72, 1.14, smoothstep(0.25, 0.75, 0.5 * fold.g + 0.5 * fan.g));
            base = mix(base, base * vec3(1.05, 1.7, 1.2), 0.35 * smoothstep(0.72, 1.0, t));
            float blot = smoothstep(0.30, 0.20, t + 0.07 * (fan.a - 0.5) + 0.05 * abs(v)) * step(0.30, own);
            base = mix(base, vec3(0.014, 0.006, 0.014), blot);
            c = Coat(base, normalize(n + across * (1.2 * (fan.g - 0.47) + 0.9 * (fold.a - 0.5)) * (0.35 + 0.65 * seen)), 0.16, tint.z, mix(1.0, 0.1, blot));
        } else if (kind == CORNFLOWER || kind == SAGE) {
            base = mix(kind == SAGE ? base * 0.8 : vec3(0.120, 0.040, 0.420), base, smoothstep(0.05, 0.45, t));
            base *= 1.0 + 0.25 * seen * (abs(fract(v * 2.5) - 0.5) * 2.0 - 0.5);
            // What has flowered already hangs there brown.
            if (kind == SAGE) base = mix(base, vec3(0.110, 0.055, 0.060), 0.7 * step(0.90, own));
            c = Coat(base, n, 0.12, tint.z, 0.70);
        } else if (kind == BELL) {
            base *= 0.86 + 0.22 * smoothstep(-0.2, 1.0, v);
            c = Coat(mix(base * 1.12, base, t), n, 0.14, tint.z, 0.85);
        } else if (kind == CLOVER) {
            base = mix(mix(base, vec3(0.62, 0.50, 0.46), 0.65), base, smoothstep(0.15, 0.80, t));
            base = mix(base, vec3(0.230, 0.130, 0.075), 0.7 * step(0.93, own));
            c = Coat(base, n, 0.08, tint.z, 0.55);
        } else if (kind == PARSLEY) {
            c = Coat(mix(vec3(0.42, 0.52, 0.20), base, 0.35 + 0.65 * t), n, 0.05, tint.z, 0.50);
        } else if (kind == HEART) {
            // Florets in their spirals, those in the middle still green.
            float spots = seen;
            base = mix(base, vec3(0.420, 0.380, 0.030), 0.5 * smoothstep(0.65, 1.0, t));
            c = Coat(base * (0.80 + 0.45 * hashed(floor(p.xy * 900.0))), n, 0.10, tint.z, 0.15);
        } else {
            base = which > 0.70 ? mix(vec3(0.070, 0.045, 0.022), vec3(0.190, 0.130, 0.070), own) : mix(DARK[DARKS], PALE[DARKS], t);
            c = Coat(base, n, 0.15, tint.z, 0.10);
        }
        // What stands farther off is drawn with blades that stand for many:
        // their own sides would be too bold.
        c.n = normalize(mix(c.n, vec3(0.0, 0.0, 1.0), 0.42 * smoothstep(20.0, 110.0, far)));
    }
    if (dot(c.n, dir) > 0.0) c.n = normalize(c.n - 1.02 * dot(c.n, dir) * dir);
    oBase = vec4(max(c.base, 0.0), clamp(c.through, 0.0, 1.0));
    oFaces = vec4(folded(c.n), clamp(c.gloss, 0.0, 1.0), clamp(c.open, 0.0, 1.0));
}
