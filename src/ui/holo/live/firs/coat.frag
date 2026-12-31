// What all of it is of: snow in its grains, needles, bark, stone and ice.
// Reckoned once for each point of the picture, from what first.frag left
// there.
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uFolded;
uniform highp sampler2D uPlace;
uniform highp sampler2D uPlaces;
uniform highp sampler2DArray uTwigs;
ON(0) out vec4 oBase;    // the color, and how much light goes through it: past 1 it is snow
ON(1) out vec4 oFaces;   // the way it faces, how it shines, and how open it lies

// The sheets of skins.rs.
const float POWDER = 0.0, PLATES = 1.0, PAPER = 2.0, SCALES = 3.0, ROCK = 4.0, FROZEN = 5.0, GRAIN = 6.0;

vec3 vRest;              // where it is
vec4 vTint;
vec3 vOn;                // where on the thing itself, in meters
mat3 vTurn;              // from there to the world

vec2 folded(vec3 n) {
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    return n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.y < 0.0 ? -1.0 : 1.0);
}

struct Coat { vec3 base; vec3 n; float gloss, open, through; };

// Snow over anything: `thick` is how much light has to go through.
Coat snowy(vec3 n, float open, float thick, float much) {
    vec3 a, b, c;
    float near = smoothstep(0.012, 0.002, gPixel);
    vec2 wide = skin(POWDER, vOn, 0.62, a), mid = skin(POWDER, vOn + 0.37, 0.21, b), fine = skin(POWDER, vOn + 0.71, 0.058, c);
    vec3 lean = (0.42 * a + 0.36 * b * near + 0.26 * c * near) * much;
    float high = 0.45 * wide.x + 0.35 * mid.x + 0.20 * fine.x;
    Coat s;
    s.base = mix(DARK[SNOW], PALE[SNOW], smoothstep(0.2, 0.7, high));
    s.n = normalize(n - vTurn * lean);
    s.gloss = 0.0;
    s.open = open * mix(0.88, 1.0, smoothstep(0.15, 0.55, high));
    s.through = 1.0 + clamp(1.0 - thick / 0.045, 0.0, 1.0);
    return s;
}

// The snow that covers the land, with what wind, steps and trees did to it.
Coat ground(vec3 n, float open) {
    float trodden = vTint.y, to = vTint.z, far = length(vRest - uEye), near = smoothstep(26.0, 5.0, far);
    // Fine waves across the wind.
    vec2 w = mat2(0.8776, 0.4794, -0.4794, 0.8776) * vRest.xy;
    vec4 wave = noise_(vec3(w * vec2(0.09, 0.31), 0.3), 4.0), small = noise_(vec3(w * vec2(0.37, 1.07), 0.7), 1.2);
    n = normalize(n + near * vec3(0.30 * (wave.ga - 0.45) + 0.17 * (small.ga - 0.45), 0.0));
    Coat s = snowy(n, open, 0.2, 0.62 + 0.55 * trodden + 0.45 * (1.0 - open));
    s.open *= 1.0 - 0.50 * trodden;
    vec2 trod = birds_trod(vRest.xy, gAcross.xy / 0.55, gUp.xy / 0.55);
    s.base *= trodden_by_birds(trod);
    // Needles and scales of cones the trees let fall.
    vec2 q = vRest.xy * 19.0, cell = floor(q);
    float h = hashed(cell), k = hashed(cell + 71.0), a = 6.2832 * h;
    vec2 d = mat2(cos(a), sin(a), -sin(a), cos(a)) * (fract(q) - 0.3 - 0.4 * vec2(h, k));
    float litter = smoothstep(0.045, 0.015, abs(d.y)) * step(abs(d.x), 0.05 + 0.13 * k) * step(0.80 + 0.19 * smoothstep(0.50, 0.92, open), hashed(cell + 33.0)) * smoothstep(13.0, 6.0, far);
    s.base = mix(s.base, vec3(0.085, 0.055, 0.032), litter * 0.85);
    s.through = mix(s.through, 0.0, litter);
    // Down at the creek there is gravel, dark with water, and snow that has
    // soaked it up before that.
    float soaked = smoothstep(0.085, 0.030, vRest.z);
    s.base *= mix(vec3(1.0), vec3(0.50, 0.58, 0.66), soaked);
    s.gloss = 0.5 * soaked;
    float bed = smoothstep(0.018, -0.030, vRest.z + 0.03 * (small.g - 0.5));
    if (bed > 0.0) {
        vec3 lean, more;
        vec2 g = skin(GRAIN, vRest, 0.42, lean), r = skin(ROCK, vRest, 0.55, more);
        vec4 mid = noise_(vRest / 0.6, 0.6);
        vec3 sand = mix(vec3(0.030, 0.026, 0.021), vec3(0.165, 0.140, 0.108), 0.55 * g.x + 0.45 * r.x) * (0.65 + 0.7 * mid.g);
        sand = mix(sand, vec3(0.052, 0.058, 0.024), 0.5 * smoothstep(0.45, 0.65, mid.a));
        s.base = mix(s.base, sand, bed);
        s.n = normalize(mix(s.n, n - 0.8 * lean - 0.6 * more, bed));
        s.through = mix(s.through, 0.0, bed);
        s.gloss = mix(s.gloss, 0.8, bed);
    }
    return s;
}

// What the last storm drove against bark and stone, from the left, and what
// has come to rest on them.
float blown(vec3 n, float high) {
    vec4 a = noise_(vOn * vec3(1.0, 1.0, 0.4) / 0.55, 0.55), b = noise_(vOn / 0.19, 0.19);
    float side_ = dot(n, normalize(vec3(-0.93, -0.20, 0.28))) + 1.15 * (a.g - 0.50) + 0.45 * (b.g - 0.5) - 0.55 * (high - 0.5);
    float up = n.z + 0.55 * (b.a - 0.5) - 0.35 * (high - 0.5);
    return max(0.80 * smoothstep(0.98, 1.26, side_), smoothstep(0.42, 0.68, up));
}

// And what of it packed on to a bole `high` over the ground: all white at the
// foot, then in patches, and farther up on the side it came from.
float stuck(vec3 n, float high) {
    float side_ = max(dot(n, normalize(vec3(-0.93, -0.20, 0.0))), 0.0), top = 0.05 + 0.15 * side_;
    float a = noise_(vOn * vec3(1.0, 1.0, 0.8) / 0.30, 0.30).g, b = noise_(vOn / 0.10, 0.10).a, c = noise_(vOn / 0.034, 0.034).g;
    float much = 0.46 * a + 0.32 * b + 0.22 * c + 0.40 * exp(-max(high, 0.0) / top) - 0.15 - 0.20 * smoothstep(1.0, 3.5, high / top);
    return smoothstep(0.49, 0.56, much);
}

Coat covered(Coat c, vec3 n, float much, float open) {
    if (much <= 0.0) return c;
    Coat s = snowy(n, open, 0.01, 0.8);
    c.base = mix(c.base, s.base, much);
    c.n = normalize(mix(c.n, s.n, much));
    c.gloss *= 1.0 - much;
    c.through = much > 0.5 ? 1.25 : c.through;
    c.open = mix(c.open, s.open, much);
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vRest = place.xyz;
    vTint = texelFetch(uBase, at, 0);
    vec4 kept = texelFetch(uFaces, at, 0);
    vec2 flat_ = texelFetch(uFolded, at, 0).zw;
    if (kept.w < -3.0) {
        // A bird: bird.frag has said it all.
        oBase = vTint;
        oFaces = vec4(flat_, kept.x, kept.y);
        return;
    }
    bool land = kept.w < -1.0;
    vOn = vRest;
    vTurn = mat3(1.0);
    vec4 is = vec4(0.0), how = vec4(1.0);
    float hue = 0.5, near = 1.0;
    if (!land) {
        // The same as in first.vert.
        ivec2 which = ivec2(kept.xy + 0.5) * ivec2(1, 2);
        is = texelFetch(uPlaces, which, 0);
        how = texelFetch(uPlaces, which + ivec2(0, 1), 0);
        vTurn = turned(is, standing(how));
        hue = clamp(how.y / 9.0, 0.0, 1.0);
        vOn = (vRest - is.xyz) * vTurn + 7.0 * fract(how.y * 3.7);
    }
    vec3 off = vRest - uEye, dir = normalize(off), n = unfold(flat_);
    gOut = n * vTurn;
    measure(off, n, vTurn);
    // Many pictures make one: each may be finer than its own points.
    gAcross *= 0.55;
    gUp *= 0.55;
    gPixel *= 0.65;
    int kind = int(vTint.x);
    float open = clamp(fract(vTint.x) / 0.9, 0.0, 1.0);
    Coat c = Coat(vec3(0.5), n, 0.0, open, 0.0);
    if (kind == GROUND) c = ground(n, open);
    else if (kind == SNOW) c = snowy(n, open, vTint.w, 1.0);
    else if (kind == SPRAY) {
        float fine = log2(max(gPixel * 1024.0 / 0.52, 0.25)) + 0.6, luck = fract(vTint.z) / 0.9;
        vec4 t = textureLod(uTwigs, vec3(vTint.y * 0.5 + 0.5, vTint.w, floor(vTint.z + 0.001)), clamp(fine - 1.5 * smoothstep(12.0, 40.0, length(off)), 0.0, 5.0));
        float turn = kept.z > 5.0 ? kept.z - 10.0 : kept.z, wood = smoothstep(0.20, 0.14, t.r);
        mat3 f = framed(n);
        vec3 along = f[0] * cos(turn) + f[1] * sin(turn), across = cross(n, along) * (kept.z > 5.0 ? -1.0 : 1.0);
        vec2 lean = t.gb * 2.0 - 1.0;
        c.n = normalize(n * 0.75 + across * lean.x + along * lean.y);
        float light = smoothstep(0.22, 0.85, t.r), old = fract(luck * 7.0 + hue * 3.0);
        c.base = mix(DARK[SPRAY], PALE[SPRAY], clamp(0.85 * light + 0.35 * (old - 0.5), 0.0, 1.0));
        c.base *= mix(vec3(0.86, 0.98, 1.16), vec3(1.16, 1.02, 0.78), hue);
        // A few died, and stayed.
        c.base = mix(c.base, vec3(0.110, 0.062, 0.028), 0.75 * step(0.965, luck));
        c.base = mix(c.base, vec3(0.105, 0.060, 0.034), wood);
        c.through = 0.35;
        c.gloss = 0.30 * (1.0 - wood);
        // Rime sits on their tips, and where the sky looks in.
        vec4 rime = noise_(vOn / 2.3, 2.3);
        float white = 0.62 * smoothstep(0.36, 0.80, 0.55 * rime.g + 0.30 * light + 0.18 * n.z + 0.20 * vTint.w * open) * smoothstep(0.15, 0.75, light + 0.25 * open);
        c.base = mix(c.base, vec3(0.80, 0.84, 0.90), white);
        c.gloss *= 1.0 - white;
        c.open = open * mix(0.45, 1.0, light);
    } else if (kind == PINE) {
        vec3 a, b;
        float up = smoothstep(3.0, 10.0, vTint.w);
        vec2 large = skin(PLATES, vOn, 0.85, a), small = skin(PLATES, vOn + 0.4, 0.27, b);
        float high = 0.6 * large.x + 0.4 * small.x;
        vec4 wide = noise_(vOn / 1.9, 1.9);
        vec3 gray = mix(DARK[PINE], PALE[PINE], smoothstep(0.22, 0.85, high)), red = mix(vec3(0.120, 0.045, 0.020), vec3(0.420, 0.190, 0.080), smoothstep(0.2, 0.8, high));
        c.base = mix(gray, red, clamp(up + 0.35 * smoothstep(0.55, 0.75, wide.g), 0.0, 1.0));
        c.base *= mix(0.42, 1.0, smoothstep(0.75, 0.25, large.y)) * (0.80 + 0.4 * wide.b);
        c.base = mix(c.base, vec3(0.200, 0.225, 0.175), 0.45 * smoothstep(0.60, 0.68, noise_(vOn / 0.7, 0.7).a) * (1.0 - up));
        c.n = normalize(n - vTurn * (1.5 * a + 0.9 * b));
        c.open = open * mix(0.45, 1.0, smoothstep(0.2, 0.6, high));
        c = covered(c, n, max(blown(n, high), stuck(n, vRest.z - is.z - 0.05)), open);
    } else if (kind == BIRCH) {
        // White paper with dark lines across, burst open at its foot, where
        // it is as furrowed as any old bark.
        vec3 a, b, d;
        vec2 skin_ = skin(PAPER, vOn, 0.58, a), small = skin(POWDER, vOn, 0.10, b);
        vec4 wide = noise_(vOn * vec3(1.0, 1.0, 0.5) / 0.9, 0.9);
        c.base = mix(DARK[BIRCH], PALE[BIRCH], smoothstep(0.2, 0.6, skin_.x));
        c.base = mix(c.base, vec3(0.46, 0.27, 0.17), 0.40 * smoothstep(0.50, 0.72, wide.b));
        c.base = mix(c.base, vec3(0.045, 0.034, 0.029), 0.86 * skin_.y);
        vec2 burst = skin(PLATES, vOn, 0.30, d);
        float high = vRest.z - is.z - 0.05, foot = 0.34 * exp(-max(high, 0.0) * 2.6), scar = smoothstep(0.60, 0.70, noise_(vOn * vec3(1.0, 1.0, 1.9) / 1.1 + 0.3, 1.1).a + foot + 0.22 * (burst.x - 0.5));
        c.base = mix(c.base, mix(vec3(0.022, 0.018, 0.016), vec3(0.170, 0.150, 0.132), smoothstep(0.35, 0.85, burst.x)) * (0.7 + 0.6 * small.x), scar);
        c.n = normalize(n - vTurn * (0.8 * a * (1.0 - scar) + scar * (0.3 * b + 1.4 * d)));
        c.gloss = 0.18 * (1.0 - scar);
        c = covered(c, n, max(blown(n, 0.5 + 0.5 * scar) * 0.9, stuck(n, high)), open);
    } else if (kind == SPRUCE) {
        vec3 a;
        vec2 bark = skin(SCALES, vOn, 0.36, a);
        c.base = mix(DARK[SPRUCE], PALE[SPRUCE], smoothstep(0.2, 0.8, bark.x)) * (0.75 + 0.5 * noise_(vOn / 0.8, 0.8).g);
        c.base = mix(c.base, vec3(0.195, 0.225, 0.180), 0.55 * smoothstep(0.56, 0.66, noise_(vOn / 0.5 + 0.2, 0.5).a));
        c.n = normalize(n - vTurn * a * 1.2);
        if (vTint.z == 0.0) { c.base = vec3(0.010, 0.019, 0.013); c.n = n; }
        else if (vTint.w < -0.5) {
            // Sawn through: rings, and a crack.
            float v = vTint.y, ring = noise_(vOn / 0.35, 0.35).g;
            c.base = mix(vec3(0.150, 0.085, 0.045), vec3(0.400, 0.265, 0.145), 0.55 + 0.24 * sin(v * 105.0 + 6.0 * ring) + 0.35 * (ring - 0.5)) * (0.60 + 0.40 * v);
            c.n = n;
        } else c = covered(c, n, max(blown(n, bark.x), vTint.z > 0.95 ? stuck(n, vRest.z - is.z - 0.05) : 0.0), open);
    } else if (kind == TWIG) {
        vec3 a;
        vec2 bark = skin(SCALES, vOn, 0.13, a);
        c.base = mix(DARK[TWIG], PALE[TWIG], clamp(0.5 * vTint.z + 0.7 * (bark.x - 0.3), 0.0, 1.0));
        c.base = mix(c.base, vec3(0.180, 0.200, 0.160), 0.5 * smoothstep(0.58, 0.68, noise_(vOn / 0.24, 0.24).a));
        c.n = normalize(n - vTurn * a * 0.8);
        // Hoar frost all over the thin ones.
        float rime = noise_(vOn / 0.16, 0.16).g;
        c = covered(c, n, max(max(blown(n, bark.x), stuck(n, 1.6 * (vRest.z - is.z - 0.07))), 0.85 * smoothstep(0.42, 0.60, rime + 0.30 * n.z + 0.22 * (0.4 - vTint.z))), open);
    } else if (kind == STONE) {
        vec3 a, b;
        vec2 r = skin(ROCK, vOn, 0.55, a), f = skin(ROCK, vOn + 0.6, 0.17, b);
        float high = 0.6 * r.x + 0.4 * f.x;
        vec4 wide = noise_(vOn / 0.7, 0.7);
        c.base = mix(DARK[STONE], PALE[STONE], smoothstep(0.2, 0.8, high + 0.3 * (wide.g - 0.5))) * mix(vec3(0.85, 0.93, 1.05), vec3(1.15, 1.0, 0.85), hue);
        c.base = mix(c.base, vec3(0.215, 0.225, 0.150), 0.55 * smoothstep(0.58, 0.66, wide.a) * smoothstep(0.05, 0.2, vRest.z));
        c.n = normalize(n - vTurn * (1.3 * a + 0.8 * b));
        // Splashed as high as the creek reaches, with a glaze of ice there.
        float wet = smoothstep(0.13, 0.02, vRest.z + 0.06 * (wide.b - 0.5));
        c.base *= mix(1.0, 0.45, wet);
        c.gloss = mix(0.12, 1.0, wet);
        if (vTint.y < 0.5) c = covered(c, n, blown(n, high) * (1.0 - wet), open);
    } else if (kind == STRAW) {
        c.base = mix(DARK[STRAW], PALE[STRAW], vTint.z) * (0.55 + 0.6 * vTint.w);
        c.through = 0.55;
        c = covered(c, n, 0.8 * smoothstep(0.50, 0.62, noise_(vOn / 0.12, 0.12).g + 0.2 * vTint.w), 1.0);
    } else if (kind == LEAF) {
        // Curled and dry, thin enough for the sun.
        float side_ = abs(vTint.y), to = abs(fract(vTint.w * 7.0 - 1.6 * side_) - 0.5), vein = smoothstep(0.34, 0.48, to), luck = vTint.z;
        c.base = mix(DARK[LEAF], PALE[LEAF], clamp(0.2 + 0.8 * luck + 0.8 * (noise_(vOn / 0.09, 0.09).g - 0.5), 0.0, 1.0)) * (1.0 - 0.35 * vein) * (1.0 - 0.4 * smoothstep(0.08, 0.02, side_));
        c.gloss = 0.25;
        c.through = 0.85;
        c = covered(c, n, 0.9 * smoothstep(0.60, 0.72, noise_(vOn / 0.10 + 0.5, 0.10).a + 0.25 * n.z), 1.0);
    } else if (kind == BERRY) {
        c.base = mix(DARK[BERRY], PALE[BERRY], 0.3 + 0.7 * vTint.z);
        c.gloss = 0.9;
        c.through = 0.2;
    } else if (kind == ICE) {
        // Clear over the dark at its edge, white with air and frost on land.
        vec3 a, b;
        vec2 f = skin(FROZEN, vOn, 0.80, a), g = skin(FROZEN, vOn + 0.5, 0.30, b);
        vec4 wide = noise_(vOn / 0.9, 0.9);
        float to = vTint.y, white = clamp(0.95 - 1.15 * to + 0.9 * (wide.g - 0.45) + 0.55 * (f.x - 0.4), 0.0, 1.0);
        c.base = mix(vec3(0.045, 0.062, 0.070), mix(DARK[ICE], PALE[ICE], g.x), 0.15 + 0.85 * white);
        c.base = mix(c.base, vec3(0.62, 0.70, 0.78), 0.65 * f.y * (0.3 + 0.7 * white));
        c.n = normalize(n - 0.10 * a - 0.07 * b);
        c.gloss = mix(1.15, 0.45, white);
        float dusted = smoothstep(0.50, 0.62, wide.a + 0.45 * (0.55 - to) + 0.25 * (g.x - 0.4));
        c = covered(c, n, dusted, open);
    }
    if (dot(c.n, dir) > 0.0) c.n = normalize(c.n - 1.02 * dot(c.n, dir) * dir);
    oBase = vec4(max(c.base, 0.0), clamp(c.through, 0.0, 2.0));
    oFaces = vec4(folded(c.n), clamp(c.gloss, 0.0, 1.2), clamp(c.open, 0.0, 1.0));
}
