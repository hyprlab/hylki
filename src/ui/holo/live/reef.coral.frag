// Corals, sponges, rock and sand. What of a fan is there reef.cover.frag has
// said already.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how open, made like what, how far out, how young
in float vHue;
in vec3 vOn;
uniform sampler2D uLeaves;

// See colony.rs.
const int BRANCH = 0, MAZE = 1, LOBES = 2, PLATE = 3, LEAF = 4, ROCK = 5, FLUFF = 6, SPONGE = 7, FLESH = 8, MANTLE = 9, FAN = 10;

// The colors of what lives: where it is old, over most of it, and where it
// still grows.
void living(int hue, out vec3 old, out vec3 most, out vec3 young) {
    if (hue == 0) { old = vec3(0.130, 0.060, 0.020); most = vec3(0.560, 0.310, 0.105); young = vec3(1.00, 0.840, 0.540); }
    else if (hue == 1) { old = vec3(0.030, 0.080, 0.030); most = vec3(0.200, 0.315, 0.090); young = vec3(0.640, 0.830, 0.400); }
    else if (hue == 2) { old = vec3(0.085, 0.030, 0.190); most = vec3(0.420, 0.180, 0.680); young = vec3(0.900, 0.740, 1.00); }
    else if (hue == 3) { old = vec3(0.250, 0.035, 0.090); most = vec3(0.900, 0.240, 0.380); young = vec3(1.00, 0.760, 0.800); }
    else if (hue == 4) { old = vec3(0.020, 0.050, 0.190); most = vec3(0.075, 0.250, 0.760); young = vec3(0.560, 0.860, 1.00); }
    else if (hue == 5) { old = vec3(0.250, 0.050, 0.010); most = vec3(0.920, 0.270, 0.035); young = vec3(1.00, 0.720, 0.330); }
    else if (hue == 6) { old = vec3(0.170, 0.130, 0.080); most = vec3(0.720, 0.590, 0.390); young = vec3(1.00, 0.960, 0.820); }
    else if (hue == 7) { old = vec3(0.045, 0.038, 0.040); most = vec3(0.250, 0.200, 0.170); young = vec3(0.500, 0.430, 0.360); }
    else if (hue == 8) { old = vec3(0.210, 0.008, 0.045); most = vec3(0.640, 0.030, 0.095); young = vec3(1.00, 0.400, 0.420); }
    else if (hue == 9) { old = vec3(0.200, 0.095, 0.010); most = vec3(0.860, 0.530, 0.050); young = vec3(1.00, 0.900, 0.420); }
    else { old = vec3(0.006, 0.005, 0.012); most = vec3(0.028, 0.020, 0.045); young = vec3(0.150, 0.110, 0.200); }
}

vec4 noise_(vec3 p) {
    return texture(uBlock, p);
}

vec3 hash3(ivec3 c) {
    uvec3 q = uvec3(c) * uvec3(1597334673u, 3812015801u, 2798796415u);
    uint h = q.x ^ q.y ^ q.z;
    return vec3(uvec3(h, h * 48271u, h * 69621u) >> 8u) / 16777215.0;
}

// Polyps, one a cell: the way from the nearest one's middle, and how far.
vec4 polyps(vec3 p) {
    ivec3 low = ivec3(floor(p - 0.5));
    vec4 found = vec4(0.0, 0.0, 0.0, 9.0);
    for (int i = 0; i < 8; i++) {
        ivec3 c = low + ivec3(i & 1, (i >> 1) & 1, i >> 2);
        vec3 d = p - vec3(c) - 0.5 - 0.42 * (hash3(c) - 0.5);
        float far = dot(d, d);
        if (far < found.w) found = vec4(d, far);
    }
    found.w = sqrt(found.w);
    return found;
}

// Waves of one length from all sides: where they cancel out runs a line
// that winds like the furrows of a brain. How high, and which way it climbs.
vec4 maze(vec3 p) {
    vec4 sum = vec4(0.0);
    for (int i = 0; i < 9; i++) {
        float n = float(i), z = 1.0 - (n + 0.5) / 4.5, a = 2.399963 * n;
        vec3 way = vec3(sqrt(1.0 - z * z) * vec2(cos(a), sin(a)), z);
        float at = dot(way, p) + 4.1 * n * n;
        sum += vec4(way * cos(at), sin(at));
    }
    return sum / 3.0;
}

// Rock under all that lives on it: turf, and crusts of pink, violet and rust.
vec3 crust(vec3 p, out float high) {
    float wide = noise_(p / 2.9).b, mid = noise_(p / 1.1 + 0.3).a, fine = noise_(p / 0.42).g;
    float ragged = 0.30 * (fine - 0.45);
    vec3 c = mix(vec3(0.060, 0.045, 0.038), vec3(0.250, 0.185, 0.125), clamp(0.45 + 1.6 * (mid - 0.5) + 0.9 * (fine - 0.45), 0.0, 1.0));
    c = mix(c, vec3(0.400, 0.115, 0.215), 0.85 * smoothstep(0.48, 0.58, noise_(p / 3.1 + 0.6).b + ragged));
    c = mix(c, vec3(0.210, 0.085, 0.270), 0.80 * smoothstep(0.54, 0.64, noise_(p / 3.7 + 0.8).b + ragged));
    c = mix(c, vec3(0.120, 0.150, 0.045), 0.80 * smoothstep(0.52, 0.62, noise_(p / 2.6 + 0.1).a + ragged));
    c = mix(c, vec3(0.620, 0.170, 0.030), 0.80 * smoothstep(0.64, 0.68, noise_(p / 1.7 + 0.45).b + 0.6 * ragged));
    c = mix(c, vec3(0.420, 0.340, 0.260), 0.55 * smoothstep(0.60, 0.70, wide + ragged));
    high = fine;
    return c * (0.30 + 1.40 * fine);
}

void main() {
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    int how = vHue < 0.0 ? -1 : int(vTint.y + 0.5);
    // The bed has but one side. Where it turns away it is no darker.
    if (how >= 0 && dot(n, dir) > 0.0) n = -n;
    float far = length(off), pixel = far / uSize.y;
    vec3 base, bump = vec3(0.0);
    float open = 1.0, through = 0.0, gloss = 0.0, round_ = 0.0;
    if (how < 0) {
        float fine = block(vAt * 0.77).g, lie = block(vec3(vAt.xy / 9.0, 0.3)).b;
        float grains = noise_(vAt / 0.21).g;
        float a = vAt.y * 9.0 + 2.2 * sin(vAt.x * 1.3) + 9.0 * lie;
        float ripple = sin(a);
        vec3 sand = mix(vec3(0.60, 0.53, 0.40), vec3(0.90, 0.85, 0.70), clamp(0.5 + 0.22 * ripple + 0.7 * (fine - 0.5), 0.0, 1.0));
        // Bits of coral and shell lie in it.
        sand = mix(sand, vec3(0.42, 0.34, 0.27), 0.55 * smoothstep(0.62, 0.70, noise_(vAt / 0.55 + 0.2).g)) * (0.80 + 0.42 * grains);
        float high, steep = smoothstep(0.94, 0.80, n.z), up = smoothstep(-9.2, -8.5, vAt.z + 0.5 * (fine - 0.5));
        float rocky = max(steep, up);
        base = mix(sand, crust(vAt, high), rocky);
        bump = vec3(0.0, -0.10 * cos(a), 0.0) * (1.0 - rocky) + rocky * 1.3 * (noise_(vAt / 0.9).gag - 0.45);
        bump += 0.7 * rocky * (noise_(vAt / 0.31).agb - 0.45);
        open = mix(1.0, 0.35 + 0.9 * high, rocky);
    } else {
        vec3 old, most, young;
        living(int(vHue), old, most, young);
        float tone = fract(vHue), grain = noise_(vOn / 0.33).g, wide = noise_(vOn / 0.95).b;
        // A colony is not one color all over.
        most *= mix(vec3(0.78, 0.84, 0.94), vec3(1.18, 1.10, 1.0), tone) * (0.66 + 0.68 * wide);
        float grows = vTint.w;
        open = vTint.x;
        if (how == FAN) {
            vec2 leaf = texture(uLeaves, vTint.xz).rg;
            float shut = smoothstep(0.0040, 0.0110, pixel);
            float thick = leaf.g / max(leaf.r, 0.05);
            // Darker at the foot, and furred with pale polyps toward the edge.
            base = mix(mix(old, most, 0.45 + 0.55 * smoothstep(0.05, 0.55, vTint.w)), young, 0.45 * vTint.w * vTint.w + 0.35 * smoothstep(0.60, 0.95, thick));
            base *= (0.34 + 0.90 * thick) * (0.60 + 0.8 * noise_(vOn / 0.14).g);
            vec2 s = vec2(dFdx(leaf.g), dFdy(leaf.g)) * (1.0 - shut);
            bump = -0.9 * (uRight * s.x / length(uRight) + uUp * s.y / length(uUp));
            open = 0.60 + 0.40 * vTint.z;
            through = 0.55;
        } else if (how == ROCK) {
            float high;
            base = crust(vOn, high);
            // The clam's shells are cleaner than that.
            base = mix(base, vec3(0.70, 0.62, 0.50) * (0.6 + 0.8 * grain), 0.75 * vTint.w);
            bump = 1.2 * (noise_(vOn / 0.55).gag - 0.45) + 0.9 * (noise_(vOn / 0.21).agb - 0.45);
            open *= 0.35 + 0.95 * high;
        } else if (how == MAZE) {
            vec4 m = maze(vOn * 62.0 + 3.0 * (noise_(vOn / 0.9).gab - 0.5));
            float seen = 1.0 - smoothstep(0.004, 0.014, pixel);
            float ridge = mix(0.55, smoothstep(-0.55, 0.45, m.w), seen);
            // Its floors are of another color than its walls.
            base = mix(mix(old * 1.8, most * vec3(0.7, 1.15, 0.8), 0.45), mix(most, young, 0.45), ridge);
            base *= 0.82 + 0.36 * grain;
            bump = -0.62 * seen * m.xyz * smoothstep(1.2, 0.5, abs(m.w));
            open *= 0.45 + 0.60 * ridge;
        } else if (how == MANTLE) {
            // Bright flesh, darker toward the slit, with rings of light in it.
            float t = vTint.z;
            vec2 q = vec2(vTint.w * 40.0, t * 7.0) + 2.6 * (noise_(vOn / 0.25).gb - 0.5);
            float eyes = smoothstep(0.55, 0.20, length(fract(q) - 0.5));
            base = mix(old * 0.7, most, smoothstep(0.02, 0.30, t));
            base = mix(base, young, 0.80 * eyes * smoothstep(0.10, 0.45, t));
            base = mix(base, vec3(0.03, 0.22, 0.24), 0.75 * smoothstep(0.90, 0.97, t));
            bump = 0.5 * (noise_(vOn / 0.17).gab - 0.45);
            gloss = 0.30;
            through = 0.25;
        } else {
            // Polyps, as large as those of its kind are.
            float many = how == BRANCH ? 82.0 : how == PLATE ? 105.0 : how == LOBES ? 125.0 : how == LEAF ? 70.0 : how == FLUFF ? 95.0 : how == SPONGE ? 46.0 : 90.0;
            float seen = 1.0 - smoothstep(0.25, 0.75, pixel * many);
            vec4 p = vec4(0.0, 0.0, 0.0, 0.45);
            if (seen > 0.0) p = polyps(vOn * many);
            float knob = mix(0.5, smoothstep(0.62, 0.18, p.w), seen);
            if (how == BRANCH) {
                base = mix(mix(old * 1.5, most, smoothstep(0.10, 0.70, open)), young, 0.94 * grows);
                base = mix(base * 0.72, mix(base, young, 0.30), knob);
                bump = seen * 0.62 * p.xyz;
                round_ = 0.25;
            } else if (how == PLATE) {
                // Grown out from the middle, ring by ring.
                float ring = 0.5 + 0.5 * sin(vTint.z * 30.0 + 5.0 * noise_(vOn / 0.7).b);
                base = mix(most * (0.66 + 0.26 * ring), young, 0.92 * grows) * mix(0.75, 1.15, knob);
                bump = seen * 0.45 * p.xyz + 0.4 * (grain - 0.45);
                round_ = 0.2;
            } else if (how == LOBES) {
                // Fine pores, and scars where fish have fed.
                base = mix(most, young, 0.42 * grows) * mix(1.12, 0.70, knob) * (0.76 + 0.5 * grain);
                base = mix(base, young * 0.85, 0.50 * smoothstep(0.62, 0.66, noise_(vOn / 1.1 + 0.2).a + 0.10 * grain));
                bump = -seen * 0.42 * p.xyz + 0.5 * (noise_(vOn / 0.6).gag - 0.45);
            } else if (how == LEAF) {
                // Knobs stand in rows that run out to a pale edge.
                base = mix(most * (0.70 + 0.30 * sin(vTint.z * 24.0 + 6.0 * wide)), young, 0.95 * grows);
                base = mix(base * 0.80, mix(base, young, 0.40), knob);
                bump = seen * 0.55 * p.xyz;
                through = 0.22;
            } else if (how == FLUFF) {
                // A pale clear stalk with white needles in it, and tufts.
                float needles = smoothstep(0.60, 0.68, noise_(vOn / vec3(0.10, 0.10, 0.45)).g);
                vec3 stalk = mix(mix(most, vec3(1.0, 0.80, 0.80), 0.62), vec3(1.0), 0.6 * needles);
                vec3 tuft = mix(most * 0.55, mix(most, young, 0.75), clamp(0.6 * knob + 0.9 * (noise_(vOn / 0.09).g - 0.25), 0.0, 1.0)) * (0.55 + 0.6 * open);
                base = mix(stalk * (0.5 + 0.6 * open), tuft, smoothstep(0.3, 0.9, grows));
                bump = seen * 1.0 * p.xyz * grows;
                through = 0.40;
                round_ = 0.35;
            } else if (how == SPONGE) {
                float holes = mix(0.72, smoothstep(0.16, 0.40, p.w), seen);
                base = mix(old * 0.6, mix(most, young, 0.40 * grows), mix(holes, 1.0, 0.25)) * (0.70 + 0.55 * grain);
                base *= 1.0 - 0.75 * vTint.z;
                bump = -seen * 0.35 * p.xyz + 1.0 * (noise_(vOn / 0.27).gag - 0.45);
            } else {
                // Soft and a little clear, with paler ends.
                base = mix(mix(old * 1.7, most, smoothstep(0.15, 0.80, open)), young, 0.85 * grows);
                base *= mix(0.62, 1.25, vTint.z < 0.999 ? knob : 0.6);
                bump = vTint.z < 0.999 ? seen * 0.75 * p.xyz : vec3(0.0);
                through = 0.38;
                gloss = 0.05;
                round_ = 0.35;
            }
        }
        base = mix(old * base * 2.0, base, 0.25 + 0.75 * open);
        // The water takes some of the color again.
        base = max(mix(vec3(dot(base, vec3(0.3, 0.6, 0.1))), base, 1.28) * vec3(1.16, 1.02, 1.0), 0.0);
    }
    n = normalize(n + bump);
    float sun = sun_at(vAt + vec3(0.0, 0.0, 0.05)), waves = caught(vAt);
    float faces = max(dot(n, LIGHT), 0.0);
    faces = mix(faces, 0.5 + 0.5 * dot(n, LIGHT), round_);
    vec3 light = base * (vec3(1.72, 1.74, 1.52) * (faces + through * 0.6 * max(-dot(n, LIGHT), 0.0)) * sun * (0.52 + 1.25 * waves));
    // From all sides comes blue light, less where it is hemmed in.
    light += base * vec3(0.23, 0.40, 0.50) * (0.55 + 0.45 * n.z) * (0.30 + 0.70 * sun) * (0.25 + 0.75 * open);
    // Near by there is light enough for all colors.
    light += base * vec3(0.56, 0.42, 0.38) * (0.25 + 0.75 * max(-dot(n, dir), 0.0)) * (0.30 + 0.70 * open) * exp(-far * 0.10);
    // The sand throws some back up.
    light += base * vec3(0.18, 0.24, 0.24) * max(-n.z, 0.0) * open;
    if (gloss > 0.0) light += gloss * vec3(1.3, 1.5, 1.4) * pow(max(dot(reflect(dir, n), LIGHT), 0.0), 24.0) * sun;
    // What is far is lost in the blue, long before the sand ends.
    light *= exp(-pow(far / 27.0, 3.0));
    oColor = vec4(shown(watery(light, off)), 1.0);
}
