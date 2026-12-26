// The skins of corals, sponges, rock and sand: what they are of, not how they
// are lit.
in vec3 vRest;
in vec3 vFaces;
in vec4 vTint;           // how open, made like what, how far out, how young
flat in float vHue;
in vec3 vOn;
in vec3 vOut;
flat in mat3 vTurn;
in vec4 vIs;
in vec4 vWas;
uniform vec3 uEye;
uniform vec2 uSize;
uniform float uTurn;
uniform vec3 uLiving[48];
uniform highp sampler3D uBlock;
uniform highp sampler2DArray uSkins;
uniform sampler2D uLeaves;

// See colony.rs and growth.rs.
const int BRANCH = 0, MAZE = 1, LOBES = 2, PLATE = 3, LEAF = 4, ROCK = 5, FLUFF = 6, SPONGE = 7, FLESH = 8, MANTLE = 9, FAN = 10, TURF = 11, STARS = 12, TWIGS = 13;

// The sheets of skins.rs.
const float CUPS = 0.0, PORES = 1.0, STONE = 2.0, GRAIN = 3.0;

vec3 gOut;               // the way it faces, on the thing itself

vec4 noise_(vec3 p) {
    return texture(uBlock, p);
}

// A skin laid on from three sides, `size` meters to the sheet: how high it is
// there, how it leans, and which of its patches this is.
vec2 skin(float which, vec3 p, float size, out vec3 lean) {
    vec3 w = pow(abs(gOut), vec3(5.0));
    w /= w.x + w.y + w.z;
    p /= size;
    vec4 a = texture(uSkins, vec3(p.yz, which)), b = texture(uSkins, vec3(p.zx + 0.37, which)), c = texture(uSkins, vec3(p.xy + 0.71, which));
    vec2 sa = a.gb * 2.0 - 1.0, sb = b.gb * 2.0 - 1.0, sc = c.gb * 2.0 - 1.0;
    lean = w.x * vec3(0.0, sa) + w.y * vec3(sb.y, 0.0, sb.x) + w.z * vec3(sc, 0.0);
    return w.x * a.ra + w.y * b.ra + w.z * c.ra;
}

// Rock under all that lives on it: turf, crusts of pink and violet, films of
// sponge, and bare stone where a fish has fed.
vec3 crust(vec3 p, out float high, out vec3 lean) {
    vec3 fine;
    vec2 s = skin(STONE, p, 0.62, lean), f = skin(STONE, p + 3.1, 0.17, fine);
    lean += 0.8 * fine;
    high = 0.62 * s.x + 0.38 * f.x;
    vec4 wide = noise_(p / 2.3), mid = noise_(p / 0.83 + 0.4);
    float rag = 0.55 * (high - 0.5) + 0.25 * (mid.g - 0.45);
    vec3 turf = mix(vec3(0.052, 0.048, 0.026), vec3(0.150, 0.125, 0.062), f.x);
    vec3 c = mix(turf, vec3(0.105, 0.085, 0.060), smoothstep(0.35, 0.65, mid.a));
    vec3 pink = mix(vec3(0.200, 0.060, 0.095), vec3(0.430, 0.185, 0.235), smoothstep(0.35, 0.8, high));
    c = mix(c, pink, 0.90 * smoothstep(0.50, 0.56, wide.b + rag));
    vec3 mauve = mix(vec3(0.110, 0.055, 0.120), vec3(0.290, 0.190, 0.300), high);
    c = mix(c, mauve, 0.85 * smoothstep(0.56, 0.61, noise_(p / 2.9 + 0.7).a + rag));
    c = mix(c, vec3(0.075, 0.095, 0.030) * (0.6 + high), 0.80 * smoothstep(0.55, 0.62, noise_(p / 1.6 + 0.2).b + 0.7 * rag));
    vec3 film = mix(vec3(0.420, 0.085, 0.018), vec3(0.520, 0.250, 0.030), step(0.5, wide.r));
    c = mix(c, film * (0.75 + 0.5 * f.x), 0.92 * smoothstep(0.655, 0.675, noise_(p / 1.1 + 0.55).b + 0.35 * rag));
    c = mix(c, vec3(0.480, 0.430, 0.350), 0.80 * smoothstep(0.69, 0.73, noise_(p / 0.9 + 0.15).b + 0.30 * rag));
    return c * (0.40 + 0.95 * high);
}

// What years do to a large head: it swells and pits unevenly, has been
// grazed pale in places, and has died back to rock in others.
void weathered(inout vec3 base, inout vec3 lean, inout float open, vec3 young) {
    vec3 swell, pits, hard;
    vec2 a = skin(CUPS, vOn + 0.9, 0.95, swell), b = skin(STONE, vOn + 2.2, 0.50, pits);
    float high = 0.6 * a.x + 0.4 * b.x;
    base *= 0.52 + 0.80 * high;
    lean += 0.95 * swell + 0.55 * pits;
    open *= 0.62 + 0.55 * high;
    float worn = noise_(vOn / 1.25 + 0.31).b + 0.32 * (b.x - 0.5);
    base = mix(base, mix(base, young, 0.7) * 1.15, 0.55 * smoothstep(0.52, 0.60, noise_(vOn / 0.62).g + 0.3 * (b.x - 0.5)));
    float rock;
    vec3 c = crust(vOn, rock, hard);
    float dead = smoothstep(0.640, 0.665, worn);
    base = mix(base, c, dead);
    lean = mix(lean, 1.8 * hard, dead);
}

void main() {
    vec3 off = vRest - uEye, dir = normalize(off), n = normalize(vFaces);
    bool back = dot(n, dir) > 0.0;
    if (back) n = -n;
    gOut = normalize(back ? -vOut : vOut);
    float pixel = length(off) / uSize.y;
    int how = vHue < 0.0 ? -1 : int(vTint.y + 0.5);
    vec3 base, lean = vec3(0.0), more = vec3(0.0);
    float open = 1.0, through = 0.0, gloss = 0.0, deep = 1.0;
    if (how < 0) {
        // Coral sand: ripples are in its shape; grains, bits of shell and the
        // dust that lies in the hollows are here.
        vec2 g = skin(GRAIN, vRest, 0.34, lean), wide = skin(GRAIN, vRest + 1.7, 1.27, more);
        vec4 lie = noise_(vRest / 1.9);
        base = mix(vec3(0.420, 0.345, 0.245), vec3(0.760, 0.690, 0.560), clamp(0.25 + 0.55 * g.x + 0.5 * (lie.g - 0.45), 0.0, 1.0));
        base = mix(base, vec3(0.230, 0.180, 0.130), 0.70 * smoothstep(0.80, 0.93, g.y));
        base = mix(base, vec3(0.900, 0.850, 0.780), 0.65 * smoothstep(0.17, 0.06, g.y));
        base *= 0.80 + 0.35 * wide.x;
        lean = 0.75 * lean + 0.5 * more;
        float high;
        vec3 hard, c = crust(vRest, high, hard);
        float rocky = max(smoothstep(0.92, 0.78, n.z + 0.10 * (high - 0.5)), smoothstep(-9.3, -8.7, vRest.z + 0.7 * (high - 0.5)));
        base = mix(base, c, rocky);
        lean = mix(lean, 2.0 * hard, rocky);
        open = mix(vTint.x, vTint.x * (0.40 + 0.75 * high), rocky);
    } else {
        int hue = 3 * int(vHue);
        vec3 old = uLiving[hue], most = uLiving[hue + 1], young = uLiving[hue + 2];
        float tone = fract(vHue), grows = vTint.w;
        vec4 cloud = noise_(vOn / 0.85);
        // A colony is not one color all over, and no two are the same.
        most *= mix(vec3(0.80, 0.86, 0.96), vec3(1.20, 1.08, 0.98), tone) * (0.62 + 0.76 * cloud.b);
        young *= 0.80 + 0.40 * cloud.g;
        open = vTint.x;
        if (how == FAN) {
            // Far off a fan is a picture of one.
            vec2 leaf = texture(uLeaves, vTint.xz).rg;
            // Its gaps are finer than the picture there: it lets some points
            // through instead, others in each picture.
            float shut = smoothstep(0.0035, 0.0080, pixel);
            float luck = fract(52.9829189 * fract(dot(gl_FragCoord.xy + 5.588 * mod(uTurn, 16.0), vec2(0.06711056, 0.00583715))));
            if (leaf.r < mix(0.45, 0.12 + 0.80 * luck, shut)) discard;
            base = mix(old, most, 0.35 + 0.65 * vTint.w) * (0.55 + 0.6 * leaf.g / max(leaf.r, 0.05));
            through = 0.35;
            open = 0.75;
        } else if (how == TWIGS) {
            // Bark, furred with polyps toward the ends.
            vec2 s = skin(CUPS, vOn, 0.085, lean);
            base = mix(mix(old, most, smoothstep(0.0, 0.5, grows)), young, 0.55 * smoothstep(0.55, 0.85, s.x) * (0.3 + 0.7 * grows));
            base *= 0.62 + 0.75 * s.x;
            lean *= 1.1;
            through = 0.30;
        } else if (how == ROCK) {
            float high;
            base = crust(vOn, high, lean);
            // The clam's shells are cleaner than that.
            base = mix(base, vec3(0.56, 0.49, 0.38) * (0.45 + 0.75 * high), 0.80 * grows);
            lean *= 2.0;
            open *= 0.45 + 0.70 * high;
        } else if (how == MAZE) {
            // Walls and valleys; the shape has the large ones, and this is
            // what lies on them.
            vec2 s = skin(CUPS, vOn, 0.055, lean);
            float ridge = vTint.z;
            base = mix(mix(old * 1.6, vec3(0.115, 0.190, 0.085), 0.55), mix(most, young, 0.35 * ridge), smoothstep(0.25, 0.70, ridge));
            base *= 0.72 + 0.50 * s.x;
            lean *= 0.55;
        } else if (how == STARS) {
            // Cups side by side, each with its own rim and star of ribs.
            vec2 s = skin(CUPS, vOn, 0.34, lean), f = skin(GRAIN, vOn, 0.12, more);
            float rim = smoothstep(0.45, 0.85, s.x);
            base = mix(mix(old * 1.3, vec3(0.090, 0.200, 0.090), 0.5 + 0.4 * s.y), mix(most, young, 0.45 * rim), rim) * (0.80 + 0.35 * f.x);
            lean = 1.5 * lean + 0.35 * more;
            open *= 0.45 + 0.60 * s.x;
            weathered(base, lean, open, young);
        } else if (how == MANTLE) {
            // Bright flesh, darker toward the slit, with rings of light in it.
            float t = vTint.z;
            vec2 q = vec2(grows * 46.0, t * 8.0) + 2.6 * (noise_(vOn / 0.25).gb - 0.5);
            float eyes = smoothstep(0.50, 0.15, length(fract(q) - 0.5));
            base = mix(old * 0.5, most, smoothstep(0.02, 0.35, t));
            base = mix(base, young, 0.85 * eyes * smoothstep(0.10, 0.45, t));
            base = mix(base, vec3(0.02, 0.17, 0.20), 0.80 * smoothstep(0.88, 0.97, t));
            skin(GRAIN, vOn, 0.10, lean);
            lean *= 0.35;
            gloss = 0.35;
            through = 0.30;
        } else if (how == SPONGE) {
            vec2 s = skin(PORES, vOn, 0.30, lean), f = skin(PORES, vOn + 1.3, 0.085, more);
            float hole = smoothstep(0.55, 0.20, s.x);
            base = mix(old, mix(most, young, 0.35 * grows + 0.20 * f.x), 0.35 + 0.65 * s.x) * (0.75 + 0.40 * f.x);
            base *= 1.0 - 0.72 * hole;
            base *= 1.0 - 0.80 * vTint.z;
            lean = 1.5 * lean + 0.6 * more;
            open *= 1.0 - 0.5 * hole;
            through = 0.10;
        } else if (how == TURF) {
            base = mix(old, most, vTint.x) * (0.7 + 0.6 * cloud.g);
            base = mix(base, young, 0.5 * grows);
            through = 0.55;
            deep = 0.6;
        } else if (how == LEAF) {
            vec2 s = skin(CUPS, vOn, 0.13, lean);
            float ring = 0.5 + 0.5 * sin(vTint.z * 26.0 + 6.0 * cloud.b);
            base = mix(most * (0.62 + 0.26 * ring), young, 0.95 * smoothstep(0.25, 1.0, grows));
            base *= 0.62 + 0.62 * s.x;
            lean *= 1.1;
            through = 0.35;
        } else if (how == FLUFF) {
            // A clear stalk with white needles in it, and tufts of polyps.
            vec2 s = skin(CUPS, vOn, 0.075, lean);
            float needles = smoothstep(0.62, 0.70, noise_(vOn / vec3(0.055, 0.055, 0.30)).g);
            vec3 stalk = mix(mix(most, vec3(0.90, 0.72, 0.70), 0.55), vec3(0.95), 0.75 * needles);
            base = mix(stalk, mix(most, young, 0.75 * smoothstep(0.45, 0.85, s.x)) * (0.55 + 0.65 * s.x), smoothstep(0.25, 0.7, grows));
            lean *= 1.2 * grows;
            through = 0.62;
            deep = 0.6;
        } else if (how == FLESH) {
            // Soft and a little clear, with paler ends.
            vec2 s = skin(GRAIN, vOn, 0.13, lean);
            bool arm = vTint.z > 0.999;
            base = mix(mix(old * 1.5, most, smoothstep(0.10, 0.75, vTint.x)), young, 0.90 * grows) * (arm ? 0.90 + 0.15 * s.x : 0.70 + 0.45 * s.x);
            lean *= arm ? 0.10 : 0.55;
            if (!arm) {
                // Its polyps, where they are not drawn one by one, and the
                // creases of the skin.
                vec3 dots, folds;
                vec2 d = skin(CUPS, vOn, 0.060, dots), w = skin(STONE, vOn + 1.1, 0.40, folds);
                base = mix(base * (0.45 + 0.45 * d.x + 0.45 * w.x), young, 0.60 * smoothstep(0.62, 0.86, d.x) * smoothstep(0.3, 0.8, gOut.z));
                lean += 0.80 * dots + 0.70 * folds;
            }
            through = arm ? 0.70 : 0.35;
            gloss = arm ? 0.10 : 0.0;
            deep = 0.55;
        } else {
            // Stony corals: cups all over, larger or smaller, paler where it
            // is young.
            float size = how == PLATE ? 0.085 : how == LOBES ? 0.115 : 0.100;
            vec2 s = skin(CUPS, vOn, size, lean), f = skin(GRAIN, vOn, 0.21, more);
            float knob = s.x;
            base = mix(mix(old * 1.25, most, smoothstep(0.05, 0.65, vTint.x)), young, 0.92 * smoothstep(0.10, 1.0, grows));
            base *= how == LOBES ? 0.95 + 0.32 * (0.5 - knob) : 0.60 + 0.66 * knob;
            base *= 0.85 + 0.30 * f.x;
            if (how == LOBES) base = mix(base, young * 0.9, 0.45 * smoothstep(0.66, 0.70, noise_(vOn / 0.9 + 0.2).a + 0.08 * f.x));
            lean = (how == LOBES ? -0.55 : 1.05) * lean + 0.20 * more;
            through = 0.10 + 0.22 * grows;
            if (how == LOBES) weathered(base, lean, open, young);
            if (how == PLATE && gOut.z < 0.0) {
                // Below a table are bare ribs, and what likes the shade.
                float high;
                vec3 hard, c = crust(vOn * 1.7, high, hard);
                float bare = smoothstep(0.0, -0.45, gOut.z) * (1.0 - 0.8 * grows);
                base = mix(base, c * 1.25, 0.80 * bare);
                lean = mix(lean, 1.9 * hard, bare);
                open *= mix(1.0, 0.45 + 0.70 * high, bare);
                through *= 1.0 - bare;
            }
        }
        base = mix(old * base * 1.6, base, 0.20 + 0.80 * min(open * 1.3, 1.0));
    }
    vec3 bent = normalize(n - vTurn * lean);
    if (dot(bent, dir) > 0.0) bent = normalize(bent - 1.02 * dot(bent, dir) * dir);
    oBase = vec4(max(base, 0.0), through);
    oFaces = vec4(bent, clamp(open, 0.0, 1.0) * deep + (1.0 - deep) * 0.8);
    oGlow = vec4(moved(vIs, vWas), folded(n));
    oPlace = vec4(vRest, (gloss > 0.0 ? SHINY + 0.45 * gloss : MATTE));
}
