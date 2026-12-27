// What all of it is of: sand as wind, feet and water have left it, leaves,
// bark, and the woods on the hills. Reckoned once for each point of the
// picture, from what first.frag left there.
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uFolded;
uniform highp sampler2D uPlace;
uniform highp sampler2D uPlaces;
ON(0) out vec4 oBase;    // the color, and how much light goes through it; for sand, less than 0, how much of the sun it leaves itself
ON(1) out vec4 oFaces;   // the way it faces, how much it shines, and how open it lies

vec2 folded(vec3 n) {
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    return n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.y < 0.0 ? -1.0 : 1.0);
}

struct Coat { vec3 base; vec3 n; float gloss, open, through; };

vec3 vRest;
vec4 vTint;

// Somebody has walked along the water: how deep a foot went in there, and
// the sand it pushed up around itself.
float steps(vec2 p, float inland) {
    float way = 3.9 + 0.75 * sin(p.y * 0.17) + 0.35 * sin(p.y * 0.43 + 1.0);
    if (abs(inland - way) > 0.6) return 0.0;
    float along = p.y / 0.74, k = floor(along), side = mod(k, 2.0) < 1.0 ? -1.0 : 1.0;
    vec2 d = vec2((fract(along) - 0.5) * 0.74 + 0.05 * (hash(vec2(k, 1.0)) - 0.5), inland - way - side * 0.13 - 0.05 * (hash(vec2(k, 2.0)) - 0.5));
    d.y += side * 0.18 * d.x;
    // A heel and the ball of a foot.
    float heel = length(d * vec2(8.5, 14.0) + vec2(0.75, 0.0)), ball_ = length(d * vec2(6.8, 10.5) - vec2(0.55, 0.0));
    float in_ = min(heel, ball_);
    return -0.040 * smoothstep(1.10, 0.50, in_) + 0.014 * smoothstep(1.8, 1.15, in_) * smoothstep(0.85, 1.1, in_);
}

const mat2 ASKEW = mat2(0.829, 0.559, -0.559, 0.829);

// How much of the sand is trodden there, and how much the wind has smoothed
// and drawn into ripples.
vec2 used(vec2 p) {
    float where_ = textureLod(uBlock, vec3(p / 13.0, 0.2), 0.0).b;
    float wind = smoothstep(0.48, 0.66, where_);
    return vec2(1.0 - 0.75 * wind, wind);
}

float lies(vec2 p, float inland, float dry, vec2 use_, float soft) {
    float high = 0.040 * use_.x * textureLod(uSkins, vec3(p / 2.60, TROD), soft).r + 0.016 * use_.x * textureLod(uSkins, vec3(ASKEW * p / 0.97, TROD), soft + 1.4).r;
    high += 0.012 * use_.y * textureLod(uSkins, vec3(p / 1.70, RIPPLE), soft).r;
    return high * dry + steps(p, inland) * mix(0.55, 1.0, dry);
}

vec2 leaning(vec3 sheet, float high, float steep, float size) {
    return (sheet.yz * 2.0 - 1.0) * high * 512.0 / (steep * size);
}

Coat sand(float far, out float self) {
    vec2 p = vRest.xy, dx = gAcross.xy, dy = gUp.xy;
    float inland = vTint.y;
    Wet wet = wetted(p, vRest.z);
    float dry = 1.0 - smoothstep(0.0, 0.85, wet.damp);
    vec2 use_ = used(p);
    vec3 a = textureGrad(uSkins, vec3(p / 2.60, TROD), dx / 2.60, dy / 2.60).rgb;
    vec3 b = textureGrad(uSkins, vec3(ASKEW * p / 0.97, TROD), ASKEW * dx / 0.97, ASKEW * dy / 0.97).rgb;
    vec3 c = textureGrad(uSkins, vec3(p / 1.70, RIPPLE), dx / 1.70, dy / 1.70).rgb;
    vec2 lean = use_.x * (leaning(a, 0.040, 6.0, 2.60) + leaning(b, 0.016, 6.0, 0.97) * ASKEW) + use_.y * leaning(c, 0.012, 6.0, 1.70);
    lean *= dry;
    float e = 0.012 + 0.0009 * far, soft = max(log2(gPixel * 512.0 / 2.60) + 1.0, 0.0);
    lean += mix(0.55, 1.0, dry) * vec2(steps(p + vec2(e, 0.0), inland - e) - steps(p - vec2(e, 0.0), inland + e), steps(p + vec2(0.0, e), inland) - steps(p - vec2(0.0, e), inland)) / (2.0 * e);
    // Broad hollows and backs, as the last storm left them.
    float w = 0.4;
    lean += 0.16 * vec2(textureLod(uBlock, vec3((p + vec2(w, 0.0)) / 9.7, 0.35), 0.0).a - textureLod(uBlock, vec3((p - vec2(w, 0.0)) / 9.7, 0.35), 0.0).a,
                        textureLod(uBlock, vec3((p + vec2(0.0, w)) / 9.7, 0.35), 0.0).a - textureLod(uBlock, vec3((p - vec2(0.0, w)) / 9.7, 0.35), 0.0).a) / (2.0 * w) * (0.3 + 0.7 * dry);
    // The sun is so low that a heap no higher than a finger throws a shadow a
    // foot long.
    float here = lies(p, inland, dry, use_, soft);
    self = 1.0;
    if (far < 90.0) {
        float t = 0.018 + 0.0012 * far;
        for (int i = 0; i < 8; i++) {
            float over = lies(p + SUN.xy * t, inland - SUN.x * t, dry, use_, soft + 0.35 * float(i)) - here - t * SUN.z;
            self = min(self, 1.0 - smoothstep(-0.0015, 0.0055, over));
            t *= 1.55;
        }
        self = mix(self, 0.8, smoothstep(45.0, 90.0, far));
    }

    // Worn coral, paler where the wind has sorted it.
    float patches = textureLod(uBlock, vec3(p / 3.7, 0.2), 0.0).g, wide = textureLod(uBlock, vec3(p / 17.0, 0.6), 0.0).b, grain = noise_(vec3(p / 0.31, 0.2), 0.31).g;
    vec3 base = mix(vec3(0.500, 0.405, 0.300), vec3(0.680, 0.585, 0.460), clamp(0.10 + 0.50 * patches + 0.55 * wide + 0.35 * (a.x - 0.5), 0.0, 1.0));
    base *= 0.90 + 0.22 * grain;
    // Heavier dark grains gather in the hollows.
    base = mix(base, base * vec3(0.70, 0.66, 0.62), 0.55 * smoothstep(0.45, 0.20, a.x) * use_.x);
    base = mix(base, base * vec3(0.44, 0.42, 0.41), smoothstep(0.0, 1.0, wet.damp));

    // What the last tide left: weed in a broken line, and shells.
    float near = smoothstep(75.0, 30.0, far);
    float line_ = inland - 5.0 - 0.8 * sin(p.y * 0.13 + 0.6) - 2.6 * (textureLod(uBlock, vec3(p.yy / 9.0, 0.3), 0.0).a - 0.45);
    float strands = textureLod(uBlock, vec3(p.x / 0.9, p.y / 1.7, 0.9), 0.0).g * 0.6 + 0.4 * textureGrad(uSkins, vec3(p / 0.9, LACE), dx / 0.9, dy / 0.9).r;
    float weed = smoothstep(0.60, 0.0, abs(line_)) * smoothstep(0.46, 0.60, strands);
    base = mix(base, mix(vec3(0.045, 0.026, 0.014), vec3(0.150, 0.095, 0.045), grain), 0.88 * weed);
    self = mix(self, min(self, 0.6), weed);
    for (int i = 0; i < 2; i++) {
        float often = i == 0 ? 2.3 : 5.1;
        vec2 q = p * often, cell = floor(q);
        vec3 h = vec3(hash(cell), hash(cell + 11.3), hash(cell + 23.9));
        if (h.z > 0.07 + 0.34 * smoothstep(1.3, 0.0, abs(line_)) || wet.film > 0.3) continue;
        vec2 d = fract(q) - 0.25 - 0.5 * h.xy;
        d = mat2(cos(h.z * 40.0), sin(h.z * 40.0), -sin(h.z * 40.0), cos(h.z * 40.0)) * d / often;
        float size = 0.016 + 0.028 * fract(h.z * 77.7), shell = length(d * vec2(1.0, 1.5)) / size;
        vec3 hue = h.x < 0.50 ? vec3(0.800, 0.740, 0.650) : h.x < 0.75 ? vec3(0.640, 0.400, 0.320) : vec3(0.170, 0.140, 0.125);
        float whole = smoothstep(1.0 + gPixel / size, 0.85, shell) * near;
        base = mix(base, hue * (0.70 + 0.30 * sin(atan(d.y, d.x) * 9.0)), whole);
        lean = mix(lean, -d / size * 0.9, whole);
        // Its own shadow, away from the sun.
        self *= 1.0 - 0.80 * near * (1.0 - whole) * smoothstep(1.4, 0.9, length((d + 0.0) * vec2(1.0, 1.5) + SUN.xy * size * 0.8) / size);
    }

    // Foam that was left behind: a line where the wave turned back, and lace
    // on the way down that sinks away.
    vec2 now = turn_of(p.y);
    float crest = REST + RUNS * strength(now.x, p.y), up = now.y - UP, edge = 0.055 * (textureLod(uBlock, vec3(p / 5.0, 0.5), 0.0).b - 0.45);
    float left = smoothstep(0.014, 0.002, abs(vRest.z + 0.12 * edge - crest + 0.004)) * smoothstep(-0.02, 0.05, up) * exp(-max(up, 0.0) * 2.4);
    float lace = step(0.0, up) * smoothstep(crest, crest - 0.02, vRest.z) * exp(-wet.ago * 8.0) * step(1e-4, wet.ago) * 0.46;
    float cover = max(left * 0.85, lace);
    if (cover > 0.01) {
        float net = 0.62 * textureGrad(uSkins, vec3(p / 2.10, LACE), dx / 2.10, dy / 2.10).r + 0.38 * textureGrad(uSkins, vec3(p.yx / 0.83, LACE), dx.yx / 0.83, dy.yx / 0.83).r;
        float body = clamp((net + 1.25 * cover - 0.98) * 1.9, 0.0, 1.0);
        base = mix(base, vec3(0.86), smoothstep(0.0, 0.42, body) * min(cover * 2.2, 1.0) * 0.9);
    }

    // Behind the beach things grow, and leaves lie under them.
    float grown = smoothstep(8.0, 12.5, inland + 7.0 * (textureLod(uBlock, vec3(p / 11.0, 0.9), 0.0).a - 0.5));
    vec3 litter = mix(vec3(0.050, 0.030, 0.015), vec3(0.200, 0.130, 0.065), textureLod(uBlock, vec3(p / 0.8, 0.4), 0.0).g);
    base = mix(base, mix(litter, vec3(0.040, 0.062, 0.014), smoothstep(0.42, 0.60, patches)), grown);
    Coat made;
    made.base = base;
    made.n = normalize(normalize(unfold(texelFetch(uFolded, ivec2(gl_FragCoord.xy), 0).zw)) - vec3(lean * mix(1.0, 0.12, smoothstep(0.1, 0.6, wet.film)), 0.0));
    made.gloss = min(wet.film, 1.0);
    made.open = mix(1.0, 0.70 + 0.45 * a.x, dry);
    made.through = 0.0;
    return made;
}

// The hills: trees shoulder to shoulder, bare rock where it is too steep for
// them, and gullies that lie in the dark.
Coat hill(vec3 n) {
    vec3 a = textureLod(uSkins, vec3(vRest.xy / 130.0, CROWNS), max(log2(gPixel * 512.0 / 130.0), 0.0)).rgb;
    float wide = textureLod(uBlock, vRest / 420.0, 0.0).b, fine = noise_(vRest / 71.0, 71.0).g;
    vec3 trees = mix(vec3(0.014, 0.030, 0.012), vec3(0.085, 0.110, 0.036), clamp(0.75 * a.x + 0.5 * (wide - 0.4), 0.0, 1.0));
    float bare = smoothstep(0.62, 0.40, n.z + 0.30 * (fine - 0.5));
    vec3 rock = mix(vec3(0.075, 0.055, 0.045), vec3(0.260, 0.195, 0.155), textureLod(uBlock, vRest / vec3(90.0, 90.0, 31.0), 0.0).g);
    // Just over the water there is a rim the trees leave free.
    float rim = smoothstep(9.0, 3.0, vRest.z + 8.0 * (fine - 0.5));
    Coat made;
    made.base = mix(trees, rock, max(bare, 0.85 * rim));
    made.n = normalize(n - vec3((a.gb * 2.0 - 1.0) * 0.9 * (1.0 - bare), 0.0));
    made.gloss = 0.0;
    made.open = (0.45 + 0.55 * a.x) * clamp(vTint.y, 0.0, 1.0);
    made.through = 0.0;
    return made;
}

Coat leaf(int kind, vec3 n, float hue) {
    float v = vTint.y, side_ = abs(v), which = vTint.z, t = vTint.w, more = fract(vTint.x + 0.002) / 0.9;
    float own = fract(which * 7.3 + hue * 3.7), other = fract(which * 23.7 + hue * 1.71);
    vec4 cloud = noise_(vRest / vec3(1.7, 1.7, 0.9), 1.7);
    vec3 dark = vec3(0.014, 0.044, 0.010), pale = vec3(0.066, 0.128, 0.022);
    Coat c = Coat(vec3(0.0), n, 0.35, 1.0, 0.85);
    if (kind == PALM) { dark = vec3(0.022, 0.058, 0.010); pale = vec3(0.094, 0.150, 0.022); c.gloss = 0.62; }
    else if (kind == SHRUB) { dark = vec3(0.016, 0.054, 0.016); pale = vec3(0.074, 0.142, 0.032); c.gloss = 0.55; c.through = 0.65; }
    else if (kind == THICKET) { dark = vec3(0.011, 0.036, 0.009); pale = vec3(0.062, 0.118, 0.020); c.gloss = 0.42; c.open = (0.22 + 0.78 * more) * (0.45 + 0.85 * smoothstep(0.38, 0.62, noise_(vRest / 5.3, 5.3).b)); }
    else if (kind == GRASS) { dark = vec3(0.050, 0.078, 0.022); pale = vec3(0.185, 0.180, 0.066); c.gloss = 0.40; }
    else if (kind == CREEPER) { dark = vec3(0.034, 0.088, 0.018); pale = vec3(0.105, 0.185, 0.038); c.through = 0.65; }
    else if (kind == BANANA || kind == FAN) { dark = vec3(0.024, 0.070, 0.012); pale = vec3(0.100, 0.180, 0.028); c.gloss = 0.50; }
    vec3 base = mix(dark, pale, clamp(own * 0.70 + 0.9 * (cloud.g - 0.42) + (kind == THICKET ? 1.1 * (noise_(vRest / 9.0 + 0.4, 9.0).b - 0.5) : 0.0), 0.0, 1.0));
    base *= mix(vec3(0.84, 0.94, 1.18), vec3(1.26, 1.04, 0.74), hue);
    float rib = 1.0 - smoothstep(0.02, 0.14, side_);
    if (kind == PALM) {
        // The rib is pale, the tips are dry, and old leaves go yellow and
        // then brown.
        base = mix(base, vec3(0.200, 0.205, 0.070), 0.50 * rib);
        // `v` counts on past 2 for a frond that has died.
        float age = smoothstep(0.76, 0.97, own);
        base = mix(base, vec3(0.215, 0.165, 0.036), age * (0.30 + 0.5 * more));
        base = mix(base, vec3(0.170, 0.108, 0.050), smoothstep(0.78, 1.0, more + 0.30 * (other - 0.5)) * 0.85);
        if (which > 0.985) {
            base = mix(vec3(0.090, 0.052, 0.025), vec3(0.300, 0.195, 0.100), clamp(cloud.g * 0.7 + 0.5 * own, 0.0, 1.0));
            c.gloss = 0.12;
            c.through = 0.55;
        }
        // Down at the heart of the crown it is dark.
        c.open = 0.50 + 0.50 * smoothstep(0.05, 0.45, t);
    } else if (kind == PETAL) {
        vec3 tone = fract(hue * 2.9) < 0.55 ? vec3(0.560, 0.040, 0.070) : vec3(0.660, 0.270, 0.080);
        if (hue < 0.02) tone = mix(vec3(0.660, 0.560, 0.670), vec3(0.430, 0.140, 0.460), smoothstep(0.1, 0.7, t));
        base = mix(tone * 0.45, tone, smoothstep(0.0, 0.35, t));
        c.gloss = 0.05;
    } else if (kind == SHRUB || kind == CREEPER || kind == THICKET) {
        float s = abs(fract((t - 0.30 * side_) * 6.0) - 0.5);
        base = mix(base, pale * 1.5 + 0.016, max(rib * 0.7, 0.30 * smoothstep(0.40, 0.5, s)) * smoothstep(0.02, 0.008, gPixel));
        // Some turn red or yellow as they age.
        if (kind == THICKET) other = min(other + 0.02 * more, 1.0) * (other > 0.994 ? 1.0 : 0.93);
        base = mix(base, other > 0.965 ? vec3(0.250, 0.065, 0.022) : vec3(0.260, 0.200, 0.035), 0.75 * smoothstep(0.89, 0.97, other));
    } else if (kind == GRASS) {
        base = mix(base, vec3(0.300, 0.225, 0.110), 0.75 * smoothstep(0.45, 1.0, t + 0.5 * (other - 0.4)));
    }
    c.base = base;
    return c;
}

Coat wood(int kind, vec3 n, float hue) {
    float which = vTint.z, t = vTint.w, around_ = atan(n.y, n.x) / 6.2831853;
    vec4 fine = noise_(vRest / vec3(0.8, 0.8, 0.5), 0.8), finest = noise_(vRest / 0.21, 0.21), wide = noise_(vRest / 2.1, 2.1);
    Coat c = Coat(vec3(0.0), n, 0.0, 1.0, 0.0);
    if (kind == BARK) {
        // A palm's: gray, cracked upward, and with a ring for every leaf it
        // had. `v` says how far below its ring a place is.
        vec3 fiber = textureLod(uSkins, vec3(around_ * 2.0 + hue, vRest.z / 1.1, FIBER), max(log2(gPixel * 512.0 / 0.5), 0.0)).rgb;
        c.base = mix(vec3(0.070, 0.054, 0.042), vec3(0.265, 0.222, 0.180), clamp(0.25 + 0.55 * fiber.x + 0.5 * (fine.g - 0.45), 0.0, 1.0));
        c.base *= mix(0.45, 1.12, smoothstep(0.0, 0.35, vTint.y));
        c.base = mix(c.base, vec3(0.250, 0.255, 0.215) * (0.6 + 0.7 * finest.g), 0.55 * smoothstep(0.56, 0.68, wide.b + 0.25 * (fine.a - 0.5)));
        // Weather has greened the side it comes from.
        c.base = mix(c.base, vec3(0.085, 0.100, 0.045), 0.45 * smoothstep(0.2, 0.9, -n.x) * smoothstep(0.7, 0.1, t));
        vec3 side = normalize(vec3(-n.y, n.x, 0.0) + 1e-4);
        c.n = normalize(n - side * (fiber.y * 2.0 - 1.0) * 0.8 - vec3(0.0, 0.0, 1.0) * ((fiber.z * 2.0 - 1.0) * 0.35 + 0.5 * smoothstep(0.30, 0.0, vTint.y)));
        c.open = 0.55 + 0.50 * fiber.x;
    } else if (kind == NUT) {
        c.base = mix(vec3(0.090, 0.125, 0.022), vec3(0.270, 0.175, 0.085), smoothstep(0.35, 0.75, which + 0.4 * (fine.g - 0.45)));
        c.base *= 0.70 + 0.60 * noise_(vec3(vRest.xy * 5.0, vRest.z * 1.2), 1.0).g;
        c.gloss = 0.45 * smoothstep(0.7, 0.3, which);
    } else if (kind == DRIFT) {
        // Gray where the sun got at it, with the grain of the wood.
        float along = noise_(vec3(vRest.xy * 0.9, vRest.z * 7.0), 1.0).g;
        c.base = mix(vec3(0.115, 0.090, 0.074), vec3(0.380, 0.335, 0.290), along * 0.7 + 0.4 * finest.g);
        c.n = normalize(n + 0.5 * (finest.gar - 0.47));
        c.open = 0.6 + 0.6 * along;
    } else if (kind == ROCK) {
        c.base = mix(vec3(0.060, 0.052, 0.045), vec3(0.240, 0.205, 0.170), fine.g * 0.6 + 0.5 * finest.g);
        c.n = normalize(n + 0.8 * (finest.gar - 0.47) + 0.6 * (fine.agb - 0.47));
    } else {
        // Stalks: green ones, and by their number old and woody.
        c.base = mix(vec3(0.050, 0.078, 0.018), vec3(0.165, 0.165, 0.045), fract(which * 7.3));
        c.base = mix(c.base, vec3(0.095, 0.066, 0.042) * (0.6 + 0.8 * finest.g), smoothstep(0.70, 0.74, which));
        if (which > 0.985) c.base = vec3(0.215, 0.138, 0.070);
        c.gloss = which < 0.70 ? 0.35 : 0.0;
        c.open = kind == STALK && vTint.w < 0.12 ? 0.55 : 1.0;
    }
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vec4 moves = texelFetch(uFolded, at, 0);
    vTint = texelFetch(uBase, at, 0);
    vec4 kept = texelFetch(uFaces, at, 0);
    if (kept.w < -2.5) {
        // Water, which has no color of its own.
        oBase = vTint;
        oFaces = vec4(moves.zw, kept.xy);
        return;
    }
    vRest = place.xyz;
    vec3 off = vRest - uEye, dir = normalize(off), n = unfold(moves.zw);
    gOut = n;
    measure(off, n, mat3(1.0));
    // Many pictures make one: each may be finer than its own points.
    gAcross *= 0.6;
    gUp *= 0.6;
    gPixel *= 0.7;
    float hue = 0.0, self = 1.0;
    if (kept.w > -1.0) {
        ivec2 which = ivec2(kept.xy + 0.5) * ivec2(1, 2);
        vec4 is = texelFetch(uPlaces, which, 0), how = texelFetch(uPlaces, which + ivec2(0, 1), 0);
        hue = clamp(how.y / 9.0, 0.0, 1.0);
    }
    int kind = int(vTint.x + 0.002);
    Coat c;
    if (kind == SAND) c = sand(length(off), self);
    else if (kind == HILL) c = hill(n);
    else if (kind == SHRUB || kind == PALM || kind == FAN || kind == GRASS || kind == CREEPER || kind == PETAL || kind == THICKET || kind == BANANA) c = leaf(kind, n, hue);
    else c = wood(kind, n, hue);
    if (dot(c.n, dir) > 0.0 && kind != HILL) c.n = normalize(c.n - 1.02 * dot(c.n, dir) * dir);
    oBase = vec4(max(c.base, 0.0), kind == SAND ? -max(self, 0.001) : clamp(c.through, 0.0, 1.0));
    oFaces = vec4(folded(c.n), clamp(c.gloss, 0.0, 1.2), clamp(c.open, 0.0, 1.0));
}
