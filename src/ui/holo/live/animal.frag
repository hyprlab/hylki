// The coats of all that swims.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
flat in float vOwn;
in vec3 vOn;
#ifdef MADE
in vec3 vRest;
in vec3 vStill;
in vec4 vIs;
in vec4 vWas;
#endif
uniform int uKind;

float bar(float x, float at, float wide) {
    return smoothstep(wide, wide * 0.72, abs(x - at));
}

// A line as sharp as the picture has points for.
float line(float x, float wide) {
    float soft = fwidth(x) + 1e-5;
    return 1.0 - smoothstep(wide - soft, wide + soft, abs(x));
}

float edge(float from, float x) {
    float soft = fwidth(x) + 0.004;
    return smoothstep(from - soft, from + soft, x);
}

// Scales that lie over one another like tiles, `many` to the length of the
// fish: how the skin leans there, and how dark the gap before the next is.
vec3 scales(vec2 at, float many) {
    vec2 q = at * many;
    float fine = max(fwidth(q.x), fwidth(q.y));
    float there = smoothstep(0.55, 0.18, fine);
    if (there <= 0.0) return vec3(0.0);
    // The ones ahead lie on top, each with its round end to the tail.
    float row = floor(q.x);
    vec3 found = vec3(0.0);
    for (int i = 1; i >= 0; i--) {
        float r = row + float(i);
        vec2 mid = vec2(r + 0.62, floor(q.y - 0.5 * mod(r, 2.0)) + 0.5 + 0.5 * mod(r, 2.0));
        vec2 d = q - mid;
        float far = length(d * vec2(0.80, 1.0));
        if (far < 0.66) found = vec3(d * vec2(0.50, 0.75), smoothstep(0.46, 0.66, far));
    }
    return found * there;
}

// The white spots of the clown triggerfish: where, and how large.
const vec3 BLOTCHES[15] = vec3[15](
    vec3(0.232, -0.052, 0.021), vec3(0.165, -0.026, 0.026), vec3(0.092, -0.034, 0.030), vec3(0.012, -0.022, 0.027), vec3(-0.062, -0.032, 0.029),
    vec3(-0.134, -0.018, 0.021), vec3(-0.194, -0.024, 0.015), vec3(-0.240, -0.010, 0.010), vec3(0.205, -0.118, 0.027), vec3(0.130, -0.102, 0.033),
    vec3(0.046, -0.104, 0.037), vec3(-0.036, -0.106, 0.031), vec3(-0.110, -0.082, 0.022), vec3(0.098, -0.168, 0.026), vec3(0.012, -0.172, 0.023));

// The coat of a fish: `v` is how far up its side, -1 to 1. `fin` is a fin or
// the tail, and `out_` how far out on that.
vec3 coat(vec2 at, float v, float part, float out_, inout float gloss) {
    float x = at.x, z = at.y;
    bool fin = part >= TAIL && part <= OAR, tail = part == TAIL, oar = part == OAR;
    vec3 c;
    if (uKind == CLOWN) {
        c = mix(vec3(0.95, 0.22, 0.012), vec3(1.0, 0.38, 0.045), smoothstep(0.1, -0.9, v));
        float bow = 0.030 * (1.0 - v * v);
        // Three white bands, the middle one with a bulge ahead, all edged in
        // black.
        float a = abs(x - 0.262 + 0.030 * v * v) - 0.036, b = abs(x - 0.015 - 0.9 * bow) - 0.036 - 0.8 * bow, d = abs(x + 0.262) - 0.026;
        float band = min(a, min(b, d));
        if (!fin) {
            c = mix(c, vec3(0.012), edge(-0.016, -band));
            c = mix(c, vec3(0.93, 0.94, 0.92), edge(0.0, -band));
        } else {
            if (!tail && !oar) c = mix(c, vec3(0.93), edge(0.0, -b) * (1.0 - edge(0.5, out_)));
            c = mix(c, vec3(0.012), edge(tail || oar ? 0.80 : 0.70, out_));
            c = mix(c, vec3(0.80, 0.85, 0.90), edge(0.95, out_));
        }
    } else if (uKind == TANG) {
        c = mix(vec3(0.012, 0.060, 0.74), vec3(0.025, 0.150, 0.92), smoothstep(0.6, -0.6, v));
        // The black palette: along the back, and down in a loop with blue
        // in it.
        float back = z - 0.105 + 0.9 * (x - 0.02) * (x - 0.02);
        float loop = length(vec2((x + 0.050) * 0.72, z - 0.022)) - 0.128;
        float hole = length(vec2((x + 0.010) * 0.62, z - 0.030)) - 0.068;
        float dark = max(edge(0.0, back) * edge(-0.27, x) * edge(-0.40, -x), edge(0.0, -loop) * edge(0.0, hole));
        dark = max(dark, edge(-0.030, -abs(z - 0.02 - 0.12 * (x + 0.1))) * edge(0.10, -x));
        c = mix(c, vec3(0.006, 0.007, 0.024), dark);
        if (tail) {
            c = vec3(1.0, 0.70, 0.020);
            c = mix(c, vec3(0.008, 0.010, 0.030), edge(0.80, abs(vTint.w)));
        } else if (oar) c = mix(vec3(0.02, 0.10, 0.72), vec3(1.0, 0.70, 0.03), smoothstep(0.35, 0.75, out_));
        else if (fin) c = mix(vec3(0.012, 0.050, 0.62), vec3(0.006, 0.007, 0.024), edge(0.72, out_));
        c = mix(c, vec3(1.0, 0.72, 0.03), edge(-0.012, -length(vec2((x + 0.282) * 0.5, z))) * float(!fin));
        gloss = 0.12;
    } else if (uKind == SAIL) {
        c = mix(vec3(0.98, 0.62, 0.004), vec3(1.0, 0.80, 0.030), 0.5 + 0.5 * v);
        c = mix(c, vec3(1.0, 0.90, 0.36), 0.45 * line(z - 0.012, 0.010) * smoothstep(0.32, 0.0, abs(x)));
        if (fin) c = mix(vec3(1.0, 0.76, 0.02), vec3(0.95, 0.52, 0.004), out_);
        if (!fin) c = mix(c, vec3(0.97), edge(-0.010, -length(vec2((x + 0.272) * 0.45, z))));
        gloss = 0.06;
    } else if (uKind == BUTTERFLY) {
        c = mix(vec3(1.0, 0.58, 0.012), vec3(1.0, 0.76, 0.060), smoothstep(0.5, -0.8, v));
        // Thin dark lines that rise backwards, and a dark back.
        float s = (x * 0.62 + z) * 21.0;
        c = mix(c, vec3(0.50, 0.20, 0.010), 0.62 * smoothstep(0.30, 0.42, abs(fract(s) - 0.5)) * smoothstep(0.26, 0.10, x));
        c = mix(c, vec3(0.060, 0.030, 0.012), 0.80 * smoothstep(0.30, 0.95, v + 0.7 * x) * float(!fin));
        // The mask over its eye, white behind, and the black shoulder.
        float mask = x - 0.360 + 0.42 * z;
        c = mix(c, vec3(0.93, 0.93, 0.88), line(mask + 0.075, 0.030) * edge(0.0, z + 0.03));
        c = mix(c, vec3(0.010), line(mask, 0.042) * edge(-0.10, z));
        c = mix(c, vec3(0.010), edge(0.0, 0.052 - abs(x + 0.75 * z - 0.255)) * edge(0.055, z));
        if (!fin) c = mix(c, vec3(0.012), edge(-0.024, -abs(x + 0.255)) * edge(0.0, z + 0.02));
        if (tail) c = mix(vec3(1.0, 0.70, 0.03), vec3(0.02), line(out_ - 0.80, 0.06));
        else if (oar) c = vec3(1.0, 0.82, 0.30);
        else if (fin) c = mix(vec3(1.0, 0.62, 0.015), vec3(0.030, 0.015, 0.010), edge(0.86, out_));
    } else if (uKind == IDOL) {
        // Black, white, black and yellow, one behind the other.
        float s = x + 0.10 * z * sign(z);
        c = mix(vec3(0.95, 0.94, 0.84), vec3(1.0, 0.80, 0.12), smoothstep(0.02, -0.13, x) * (fin ? 1.0 : 0.85));
        c = mix(c, vec3(0.012), edge(0.0, 0.092 - abs(s - 0.285)));
        c = mix(c, vec3(0.55, 0.80, 0.95), 0.7 * line(s - 0.196, 0.006));
        c = mix(c, vec3(0.012), edge(0.0, 0.066 - abs(s + 0.200)));
        c = mix(c, vec3(0.95, 0.94, 0.90), edge(0.395, x));
        c = mix(c, vec3(1.0, 0.45, 0.02), edge(0.425, x) * edge(-0.028, z));
        c = mix(c, vec3(0.012), max(edge(0.482, x), edge(0.420, x) * edge(0.058, -z)));
        if (tail) {
            c = mix(vec3(0.012), vec3(0.70, 0.86, 0.95), line(out_ - 0.90, 0.05));
            c = mix(c, vec3(1.0, 0.80, 0.12), edge(-0.05, -out_));
        } else if (oar) c = vec3(0.90, 0.90, 0.82);
        // The streamer is white.
        if (fin && z > 0.30) c = vec3(0.95, 0.95, 0.90);
    } else if (uKind == ANGEL) {
        // Yellow lines on blue, all rising a little toward the tail.
        float s = (z + 0.16 * x + 0.55 * max(-x, 0.0) * z) * 30.0;
        float lines = smoothstep(0.24, 0.30, abs(fract(s) - 0.5));
        c = mix(vec3(0.012, 0.045, 0.40), vec3(1.0, 0.72, 0.050), lines);
        float face = x - 0.215 - 0.26 * z * z;
        c = mix(c, vec3(0.012, 0.014, 0.060), edge(0.0, 0.050 - abs(face)) * edge(-0.13, -z + 0.03));
        c = mix(c, vec3(0.10, 0.42, 1.0), max(line(face + 0.052, 0.006), line(face - 0.052, 0.006)) * edge(-0.17, z));
        float head = edge(0.055, face);
        c = mix(c, vec3(0.50, 0.55, 0.32), head);
        float mask = x - 0.392 + 0.30 * abs(z - 0.05);
        c = mix(c, vec3(0.008, 0.010, 0.045), head * edge(0.0, 0.034 - abs(mask)) * edge(-0.05, z));
        c = mix(c, vec3(0.12, 0.45, 1.0), head * max(line(mask - 0.036, 0.005), line(mask + 0.036, 0.005)) * edge(-0.05, z));
        c = mix(c, vec3(0.90, 0.92, 0.86), edge(0.445, x));
        if (tail) c = mix(vec3(1.0, 0.62, 0.02), vec3(1.0, 0.74, 0.08), out_);
        else if (oar) c = vec3(0.02, 0.05, 0.22);
        else if (fin && z < 0.0) {
            float t = fract(out_ * 3.5);
            c = mix(vec3(0.010, 0.030, 0.24), vec3(0.10, 0.42, 0.95), smoothstep(0.62, 0.74, t));
        }
        gloss = 0.14;
    } else if (uKind == ANTHIAS) {
        c = mix(vec3(1.0, 0.24, 0.10), vec3(1.0, 0.50, 0.34), smoothstep(0.4, -0.9, v));
        // Some of them are the purple ones.
        vec3 other = mix(vec3(0.74, 0.10, 0.52), vec3(0.98, 0.44, 0.50), smoothstep(0.5, -0.8, v));
        c = mix(c, other, step(0.72, vOwn));
        c = mix(c, vec3(0.80, 0.30, 0.95), 0.85 * line(z - 0.018 + 0.42 * (0.41 - x), 0.007) * edge(0.21, x) * edge(-0.415, -x));
        if (tail) c = mix(c, vec3(0.86, 0.40, 1.0), smoothstep(0.55, 1.0, abs(vTint.w)));
        else if (oar) c = mix(vec3(1.0, 0.55, 0.30), vec3(0.90, 0.10, 0.45), edge(0.55, out_));
        else if (fin) c = mix(vec3(1.0, 0.42, 0.20), vec3(0.80, 0.30, 0.90), smoothstep(0.5, 1.0, out_));
    } else if (uKind == CHROMIS) {
        c = mix(vec3(0.030, 0.42, 0.44), vec3(0.22, 0.78, 0.60), smoothstep(0.7, -0.7, v));
        c = mix(c, vec3(0.12, 0.42, 0.86), 0.55 * smoothstep(0.15, 0.95, v) + 0.25 * vOwn);
        c = mix(c, vec3(0.16, 0.45, 0.95), 0.8 * line(z - 0.026 + 0.30 * (0.408 - x), 0.006) * edge(0.36, x));
        if (fin) c = mix(vec3(0.16, 0.56, 0.62), vec3(0.42, 0.80, 0.86), out_);
        gloss = 0.32;
    } else if (uKind == FUSILIER) {
        c = mix(vec3(0.78, 0.86, 0.92), vec3(0.060, 0.30, 0.66), smoothstep(-0.45, 0.35, v));
        // One yellow line from its eye to the tail, and a dark one under it.
        float s = z - 0.030 + 0.05 * (0.2 - x) * (0.2 - x);
        c = mix(c, vec3(0.020, 0.080, 0.25), 0.8 * line(s + 0.016, 0.006) * float(!fin));
        c = mix(c, vec3(1.0, 0.78, 0.060), line(s, 0.011) * float(!fin) * edge(-0.41, -x));
        if (tail) c = mix(vec3(0.50, 0.66, 0.80), vec3(0.010, 0.015, 0.035), edge(0.72, abs(vTint.w)) * edge(0.45, out_));
        else if (fin) c = vec3(0.56, 0.70, 0.80);
        gloss = 0.55;
    } else if (uKind == PARROT) {
        // Green and pink scales, green lips, and a lined face.
        c = mix(vec3(0.030, 0.50, 0.46), vec3(0.18, 0.72, 0.52), smoothstep(-0.7, 0.5, v));
        vec3 tile = scales(at, 25.0);
        c = mix(c, vec3(0.88, 0.32, 0.36), clamp(0.80 * tile.z + 0.35 * smoothstep(0.02, -0.30, tile.x) , 0.0, 1.0) * edge(-0.25, -x));
        float face = edge(0.0, x - 0.255 - 0.35 * z * z);
        c = mix(c, vec3(0.060, 0.54, 0.56), face);
        c = mix(c, vec3(0.94, 0.42, 0.40), 0.75 * face * max(line(z + 0.012 - 0.30 * (x - 0.40), 0.010), max(line(z - 0.092 + 0.55 * (x - 0.36), 0.010), line(z - 0.030 - 0.18 * (x - 0.40), 0.005))));
        c = mix(c, vec3(0.92, 0.90, 0.74), edge(0.476, x));
        if (tail) c = mix(vec3(0.050, 0.56, 0.62), vec3(0.95, 0.36, 0.42), line(abs(vTint.w) - 0.72, 0.10));
        else if (oar) c = mix(vec3(0.92, 0.42, 0.44), vec3(0.030, 0.46, 0.66), edge(0.30, vTint.y / 9.0));
        else if (fin) c = mix(vec3(0.94, 0.40, 0.44), vec3(0.030, 0.50, 0.72), max(edge(0.78, out_), edge(-0.22, -out_)));
        gloss = 0.16;
    } else if (uKind == GRAMMA) {
        // Purple in front and gold behind, one dotted into the other.
        float to = x - 0.045 + 0.05 * v, dots = hash(floor(at * 52.0));
        c = mix(vec3(1.0, 0.66, 0.010), vec3(0.46, 0.020, 0.80), smoothstep(-0.055, 0.055, to + 0.075 * (dots - 0.5)));
        c = mix(c, vec3(0.66, 0.10, 0.92), 0.5 * smoothstep(0.1, -0.9, v) * smoothstep(0.0, 0.1, to));
        c = mix(c, vec3(1.0, 0.62, 0.05), 0.85 * line(z - 0.024 - 0.30 * (0.41 - x), 0.006) * edge(0.27, x));
        if (tail) c = vec3(1.0, 0.72, 0.03);
        else if (oar) c = vec3(0.62, 0.22, 0.86);
        else if (fin) {
            c = mix(vec3(1.0, 0.62, 0.01), vec3(0.52, 0.03, 0.86), smoothstep(-0.02, 0.10, x));
            c = mix(c, vec3(0.010, 0.006, 0.030), edge(0.0, 0.026 - length(vec2(x - 0.255, z - 0.120))));
        }
        gloss = 0.14;
    } else if (uKind == FLAME) {
        // Like embers, with a few black bars and violet at the ends of its
        // fins.
        c = mix(vec3(0.98, 0.060, 0.008), vec3(1.0, 0.30, 0.012), smoothstep(0.26, 0.02, abs(x - 0.02)) * smoothstep(1.0, 0.1, abs(v)));
        float bars = fract((x + 0.160) / 0.098), there = edge(-0.150, x) * edge(-0.235, -x);
        if (!fin) c = mix(c, vec3(0.012, 0.004, 0.012), there * edge(0.0, 0.17 - 0.09 * abs(v) - abs(bars - 0.5)));
        if (tail) c = mix(vec3(1.0, 0.22, 0.010), vec3(1.0, 0.52, 0.04), out_);
        else if (oar) c = vec3(1.0, 0.34, 0.05);
        else if (fin) {
            c = mix(vec3(0.98, 0.080, 0.008), vec3(1.0, 0.24, 0.02), out_);
            float ends = smoothstep(-0.06, -0.20, x), t = fract(out_ * 3.0 + 6.0 * x);
            c = mix(c, mix(vec3(0.020, 0.010, 0.060), vec3(0.16, 0.12, 0.95), smoothstep(0.42, 0.58, t)), ends * edge(0.25, out_));
        }
        gloss = 0.12;
    } else if (uKind == QUEEN) {
        // Blue scales with golden rims, a golden face and tail, and a crown.
        vec3 tile = scales(at, 27.0);
        c = mix(vec3(0.010, 0.30, 0.52), vec3(0.020, 0.52, 0.50), smoothstep(0.5, -0.6, v));
        c = mix(c, vec3(1.0, 0.72, 0.030), 0.78 * tile.z);
        float face = x - 0.262 - 0.10 * v;
        c = mix(c, vec3(1.0, 0.66, 0.015), edge(0.0, face));
        c = mix(c, vec3(0.020, 0.16, 0.95), edge(0.0, face) * max(line(x - 0.372 + 0.25 * abs(z - 0.02), 0.009), line(face - 0.012, 0.007)));
        c = mix(c, vec3(0.020, 0.10, 0.85), edge(0.462, x));
        float crown = length((at - vec2(0.292, 0.142)) * vec2(1.0, 1.25));
        if (!fin) {
            c = mix(c, vec3(0.05, 0.42, 1.0), edge(-0.036, -crown));
            c = mix(c, vec3(0.008, 0.016, 0.10), edge(-0.027, -crown));
        }
        if (tail) c = mix(vec3(1.0, 0.70, 0.02), vec3(1.0, 0.82, 0.08), out_);
        else if (oar) c = mix(vec3(0.020, 0.12, 0.80), vec3(1.0, 0.72, 0.03), edge(0.32, out_));
        else if (fin) {
            c = mix(vec3(0.020, 0.40, 0.55), vec3(0.95, 0.62, 0.04), smoothstep(0.35, 0.80, out_));
            c = mix(c, vec3(0.030, 0.22, 1.0), edge(0.86, out_));
        }
        gloss = 0.16;
    } else if (uKind == POWDER) {
        c = mix(vec3(0.030, 0.30, 0.92), vec3(0.13, 0.52, 1.0), smoothstep(0.5, -0.7, v));
        // A black face over a white throat, and gold along its back.
        float face = x - 0.262 - 0.70 * (z - 0.02) * (z - 0.02), throat = z + 0.075 - 0.42 * (0.42 - x);
        c = mix(c, vec3(0.94, 0.95, 0.96), edge(-0.045, face) * edge(0.0, -throat) * edge(-0.445, -x));
        c = mix(c, vec3(0.006, 0.007, 0.014), edge(0.0, face) * edge(0.0, throat));
        c = mix(c, vec3(0.94, 0.95, 0.96), 0.9 * edge(0.468, x));
        if (!fin) {
            c = mix(c, vec3(0.010, 0.030, 0.10), line(v - 0.93, 0.05) * edge(-0.30, -x));
            c = mix(c, vec3(1.0, 0.76, 0.02), edge(-0.026, -length(vec2((x + 0.272) * 0.45, z))));
        }
        if (tail) c = mix(vec3(0.80, 0.90, 0.98), vec3(0.010, 0.016, 0.05), max(edge(0.86, out_), edge(0.90, abs(vTint.w))));
        else if (oar) c = vec3(1.0, 0.78, 0.10);
        else if (fin && z > 0.0) c = mix(vec3(1.0, 0.74, 0.015), vec3(0.75, 0.88, 1.0), edge(0.90, out_));
        else if (fin) c = mix(vec3(0.90, 0.94, 0.98), vec3(0.45, 0.70, 0.95), out_);
        gloss = 0.10;
    } else if (uKind == TRIGGER) {
        // Black below its middle with large white spots, no two alike, a
        // golden net over its back and a mouth ringed in orange.
        vec2 p = at + 0.0055 * vec2(sin(43.0 * z + 6.0 * vOwn) + 0.6 * sin(71.0 * x), sin(39.0 * x + 1.7) + 0.6 * sin(67.0 * z + 4.0 * vOwn));
        c = mix(vec3(0.012, 0.012, 0.018), vec3(0.030, 0.022, 0.020), smoothstep(-0.1, 0.9, v));
        if (!fin) {
            float white = 9.0;
            for (int k = 0; k < 15; k++) white = min(white, length((p - BLOTCHES[k].xy) * vec2(0.94, 1.06)) - BLOTCHES[k].z);
            // The net: its holes are dark and of all sizes, and it frays
            // where it ends.
            vec2 q = at * vec2(29.0, 33.0);
            float one = 9.0, two = 9.0;
            for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
                vec2 g = floor(q) + vec2(i, j);
                float d = length(g + 0.5 + 0.80 * (hash2(g) - 0.5) - q);
                if (d < one) { two = one; one = d; } else two = min(two, d);
            }
            float back = 1.0 - length((p - vec2(0.045, 0.150)) / vec2(0.165, 0.118));
            float threads = smoothstep(0.52, 0.20, two - one + 0.30 * smoothstep(0.35, 0.0, back));
            c = mix(c, mix(vec3(0.94, 0.52, 0.016), vec3(1.0, 0.74, 0.070), smoothstep(0.0, 0.5, back)), threads * smoothstep(-0.02, 0.16, back));
            c = mix(c, vec3(0.92, 0.94, 0.93), smoothstep(0.0035, -0.0035, white));
            // A pale saddle runs over its snout, before the eyes.
            float saddle = abs(p.x - 0.352 + 0.30 * (z - 0.06)) - 0.017;
            c = mix(c, vec3(0.95, 0.82, 0.42), smoothstep(0.004, -0.004, saddle) * smoothstep(0.015, 0.045, z));
            // Round the mouth it is orange, with a thin line about that.
            float lips = length((at - vec2(0.505, -0.016)) * vec2(1.0, 0.92));
            c = mix(c, vec3(0.98, 0.80, 0.36), smoothstep(0.004, -0.002, abs(lips - 0.094) - 0.0035));
            c = mix(c, vec3(1.0, 0.36, 0.008), smoothstep(0.080, 0.072, lips));
            c = mix(c, vec3(1.0, 0.60, 0.10), 0.7 * smoothstep(0.040, 0.026, lips));
            // The root of its tail is pale.
            c = mix(c, vec3(0.95, 0.80, 0.36), 0.85 * smoothstep(-0.268, -0.286, p.x));
        } else if (tail) {
            c = mix(vec3(0.95, 0.82, 0.42), vec3(0.98, 0.66, 0.06), smoothstep(0.10, 0.45, out_));
            c = mix(c, vec3(0.012), max(edge(0.74, out_), edge(0.90, abs(vTint.w))));
        } else if (oar) c = mix(vec3(0.95, 0.72, 0.22), vec3(0.88, 0.90, 0.84), smoothstep(0.1, 0.5, out_));
        else if (z > 0.0 && x > 0.05) c = mix(vec3(0.020), vec3(0.75, 0.42, 0.03), 0.5 * smoothstep(0.4, 0.0, out_));
        else {
            // The soft fins are clear, with an orange line along their root.
            c = mix(vec3(0.98, 0.56, 0.030), vec3(0.50, 0.60, 0.60), smoothstep(0.06, 0.34, out_));
            c = mix(c, vec3(0.96, 0.78, 0.36), 0.6 * smoothstep(0.84, 0.97, out_));
        }
        gloss = 0.10;
    } else if (uKind == COPPER) {
        // Copper bands on silver, thinly edged in black.
        c = mix(vec3(0.93, 0.94, 0.95), vec3(0.98, 0.90, 0.74), smoothstep(0.2, 1.0, v));
        float a = abs(x - 0.318 + 0.10 * z) - 0.015, b = abs(x - 0.190 + 0.06 * z) - 0.023, d = abs(x - 0.030) - 0.029, e = abs(x + 0.135 - 0.12 * z) - 0.040;
        float band = min(min(a, b), min(d, e)), beak = 0.345 - x;
        band = min(band, max(beak, abs(z + 0.036) - 0.018));
        c = mix(c, vec3(0.10, 0.035, 0.010), edge(-0.006, -band));
        c = mix(c, vec3(1.0, 0.36, 0.012), edge(0.001, -band));
        if (!fin) c = mix(c, vec3(0.012), line(x + 0.262, 0.015));
        if (tail) c = mix(vec3(0.95, 0.96, 0.97), vec3(1.0, 0.55, 0.10), line(out_ - 0.22, 0.07));
        else if (oar) c = vec3(0.95, 0.92, 0.85);
        else if (fin) {
            // An eye on its back fin, for others to snap at.
            float spot = length(vec2(x + 0.155, z - 0.205));
            c = mix(c, vec3(1.0, 0.45, 0.03), 0.6 * edge(0.55, out_));
            c = mix(c, vec3(0.45, 0.75, 1.0), edge(-0.032, -spot));
            c = mix(c, vec3(0.008), edge(-0.024, -spot));
        }
        gloss = 0.20;
    } else {
        // The grouper: red, with blue spots all over.
        c = mix(vec3(0.80, 0.075, 0.020), vec3(0.95, 0.24, 0.10), smoothstep(0.2, -0.9, v));
        vec2 q = (fin ? vec2(x, z) : vec2(x, z)) * 21.0;
        q.x += 0.5 * mod(floor(q.y), 2.0);
        vec2 cell = floor(q);
        float d = length(fract(q) - 0.5 - 0.42 * (hash2(cell) - 0.5));
        c = mix(c, vec3(0.05, 0.03, 0.10), smoothstep(0.32, 0.24, d) * 0.7);
        c = mix(c, vec3(0.24, 0.60, 1.0), smoothstep(0.24, 0.17, d));
        if (tail || (fin && !oar)) c = mix(c, vec3(0.10, 0.22, 0.62), 0.8 * edge(0.90, out_));
        if (oar) c = vec3(0.92, 0.28, 0.08);
    }
    return c;
}

// In dwellers.frag.
void dweller(vec3 dir, inout vec3 n, out vec3 base, inout float gloss, inout float through);

void main() {
    vec3 off = vAt - uEye, dir = normalize(off), n = normalize(vFaces);
    float x = vOn.x, z = vOn.z, part = vTint.x, behind = dot(n, dir);
    bool others = uKind > MANTA && uKind != JELLY;
    // A thin fin has two sides. What is solid only faces away where its
    // points are far apart, and is bent back as little as it takes.
    bool solid = part == BODY && uKind != JELLY || part == EYE || part == SKIN || uKind == TURTLE || others && part != FIN;
    if (behind > 0.0) n = solid ? normalize(n - 1.02 * behind * dir) : -n;
    float waves = caught(vAt);
    vec3 base = vec3(0.5);
    float gloss = 0.10, cover = 1.0, through = 0.0;
    if (others) {
        dweller(dir, n, base, gloss, through);
    } else if (part == EYE) {
        // A dark ring, the iris with its rim of gold or silver, the pupil.
        float r = vTint.w;
        vec3 iris = uKind == SHARK ? vec3(0.42, 0.44, 0.40) : uKind == TURTLE ? vec3(0.020, 0.014, 0.010) : uKind == CLOWN || uKind == GROUPER || uKind == PARROT || uKind == TRIGGER ? vec3(0.62, 0.20, 0.030) : uKind == TANG || uKind == IDOL || uKind == POWDER ? vec3(0.10, 0.07, 0.05) : vec3(0.52, 0.44, 0.24);
        iris *= 0.60 + 0.7 * smoothstep(0.80, 0.62, r);
        base = mix(iris, vec3(0.002), smoothstep(0.62, 0.56, uKind == SHARK ? length(vTint.yz * vec2(1.8, 0.75)) : r));
        base = mix(base, vec3(0.012), smoothstep(0.82, 0.92, r));
        gloss = 1.0;
    } else if (uKind < SHARK) {
        bool fin = part != BODY;
        base = coat(vec2(x, z), vTint.w, part, vTint.z, gloss);
        if (fin) {
            // Rays with thinner skin between them, which lets light through.
            float ray = abs(fract(vTint.y) - 0.5) * 2.0;
            float seen = smoothstep(0.9, 0.3, fwidth(vTint.y));
            base *= 1.0 + seen * (0.30 * smoothstep(0.55, 0.95, ray) - 0.16) * (0.6 + 0.4 * vTint.z);
            n = normalize(n + seen * vec3(0.0, 0.0, 0.5 * (fract(vTint.y) - 0.5)));
            through = part == OAR ? 0.70 : 0.42;
            gloss *= 0.4;
            // Thin enough to see the water behind it.
            if (part == OAR) base = mix(base, blue(dir) * 1.3, 0.30 * seen * (1.0 - smoothstep(0.55, 0.95, ray)));
        } else {
            float many = uKind == PARROT ? 25.0 : uKind == QUEEN ? 27.0 : uKind == FUSILIER || uKind == TANG || uKind == POWDER || uKind == TRIGGER || uKind == SAIL ? 62.0 : uKind == GROUPER ? 70.0 : 44.0;
            float body = smoothstep(0.30, 0.24, x);
            vec3 tile = scales(vec2(x, z), many) * body;
            n = normalize(n + 0.55 * vec3(tile.x, 0.0, tile.y));
            base *= 1.0 - 0.30 * tile.z;
            // The cover of its gills, a slit behind that, the fine line down
            // its side, and the mouth.
            float slit = x - 0.262 + 1.5 * (z + 0.01) * (z + 0.01);
            float gill = smoothstep(0.88, 0.60, abs(vTint.w));
            base *= 1.0 - 0.42 * gill * smoothstep(0.008, 0.0, abs(slit));
            n.x += 0.55 * gill * smoothstep(0.030, 0.0, slit) * smoothstep(-0.006, 0.004, slit);
            base *= 1.0 - 0.16 * smoothstep(0.004, 0.001, abs(z - 0.055 + 0.32 * (x - 0.02) * (x - 0.02))) * smoothstep(0.24, 0.20, x) * smoothstep(-0.29, -0.25, x);
            bool wide_ = uKind == GROUPER;
            float mouth = z + (uKind == GROUPER ? 0.030 : uKind == TANG || uKind == POWDER || uKind == SAIL || uKind == BUTTERFLY || uKind == IDOL || uKind == COPPER ? 0.042 : uKind == PARROT || uKind == ANGEL || uKind == FLAME || uKind == QUEEN || uKind == TRIGGER ? 0.022 : 0.008) + (wide_ ? 0.55 : 0.30) * (0.5 - x);
            base *= 1.0 - 0.85 * smoothstep(0.0045, 0.0015, abs(mouth)) * smoothstep(wide_ ? 0.395 : 0.455, wide_ ? 0.405 : 0.463, x);
            // Darker above than below, as they all are.
            base *= mix(1.0, 0.82, smoothstep(0.2, 1.0, vTint.w));
            n = normalize(n);
        }
        // No skin has one color all over.
        vec4 cloud = block(vOn * 1.7 + vOwn);
        base *= (0.92 + 0.16 * vOwn) * (0.72 + 0.56 * mix(cloud.g, block(vOn * 6.0).g, 0.4));
    } else if (uKind == SHARK) {
        float v = vTint.w;
        // Gray above and white below, with the pale wedge on its flank.
        float wedge = 0.55 * smoothstep(0.16, -0.10, x) * smoothstep(-0.34, -0.12, x);
        base = mix(vec3(0.70, 0.73, 0.72), vec3(0.165, 0.185, 0.190), smoothstep(-0.16, 0.12, v - wedge + 0.10 * sin(x * 17.0)));
        base *= 0.78 + 0.44 * mix(block(vOn * 1.3).g, block(vOn * 5.0).g, 0.35);
        if (part != BODY) {
            base = mix(vec3(0.20, 0.22, 0.22), vec3(0.018), smoothstep(0.66, 0.80, vTint.z + (part == TAIL ? 0.25 * smoothstep(0.2, 1.0, -vTint.w) : 0.0)));
            through = 0.12;
        } else {
            for (int i = 0; i < 5; i++) {
                float s = x + 0.18 * z - 0.245 + 0.017 * float(i);
                base *= 1.0 - 0.62 * smoothstep(0.0032, 0.0008, abs(s)) * smoothstep(0.038, 0.030, abs(z + 0.002));
                n.x += 0.35 * smoothstep(0.010, 0.0, s) * step(0.0, s) * smoothstep(0.038, 0.030, abs(z + 0.002));
            }
            base *= 1.0 - 0.75 * smoothstep(0.0040, 0.0012, abs(z + 0.030 - 1.4 * (x - 0.425) * (x - 0.425) * 3.0)) * smoothstep(0.390, 0.396, x) * smoothstep(0.462, 0.456, x);
            n = normalize(n);
        }
        gloss = 0.10;
    } else if (uKind == TURTLE) {
        float grain = block(vOn * 2.7 + 0.3).g;
        if (part == BODY && vTint.w > 0.0) {
            // The big plates: five down the back, four to each side of them,
            // and a row of small ones around the edge. Where the second
            // nearest is as near as the nearest there is a seam.
            vec2 q = vec2(vTint.y, abs(vTint.z));
            float r = length(q), a = atan(q.y, q.x);
            float first = 9.0, second = 9.0, which = 0.0;
            vec2 mid = vec2(0.0);
            for (int i = 0; i < 9; i++) {
                float k = float(i);
                vec2 c = i < 5 ? vec2(0.70 - 0.345 * k, 0.0) : vec2(0.515 - 0.350 * (k - 5.0), 0.56 - 0.055 * abs(k - 6.4));
                float d = length((q - c) * vec2(1.0, i < 5 ? 1.08 : 0.86));
                if (d < first) { second = first; first = d; which = k; mid = c; } else second = min(second, d);
            }
            float seam = (second - first) * 0.5;
            vec2 from = q - mid;
            float rim = 0.845 + 0.012 * cos(a * 11.0), around_ = a / TAU * 24.0;
            if (r > rim) {
                which = 20.0 + floor(around_);
                seam = min(r - rim, (0.5 - abs(fract(around_) - 0.5)) * 0.24);
                from = vec2(r - 1.02, (fract(around_) - 0.5) * 0.22);
            } else seam = min(seam, rim - r);
            // Streaks run out from the oldest corner of each plate.
            vec2 out_ = from + vec2(-0.06, which > 4.5 && which < 9.0 ? 0.10 : 0.0);
            float way = atan(out_.y, out_.x);
            float streak = block(vec3(way * 0.95 + which * 0.37, length(out_) * 0.25, which * 0.13)).g * 0.62 + block(vec3(way * 2.3 + which * 0.71, length(out_) * 0.5, 0.4)).g * 0.38;
            base = mix(vec3(0.050, 0.030, 0.012), vec3(0.46, 0.25, 0.060), smoothstep(0.36, 0.62, streak));
            base = mix(base, vec3(0.72, 0.50, 0.18), 0.6 * smoothstep(0.60, 0.76, streak));
            // Rings of growth along the edge of each.
            base *= 0.90 + 0.10 * sin(seam * 150.0) * smoothstep(0.12, 0.02, seam);
            float soft = fwidth(seam) + 0.002;
            base = mix(vec3(0.50, 0.42, 0.22), base, smoothstep(0.006, 0.010 + soft, seam));
            vec2 slope = vec2(dFdx(seam), dFdy(seam));
            float bevel = smoothstep(0.035, 0.0, seam);
            vec3 px = dFdx(vAt), py = dFdy(vAt);
            vec3 lean = (cross(py, n) * slope.x + cross(n, px) * slope.y) / max(abs(dot(px, cross(py, n))), 1e-9);
            n = normalize(n - 0.12 * bevel * lean * sign(dot(px, cross(py, n))));
            // Weed and dust take the shine off in places.
            base = mix(base, vec3(0.16, 0.20, 0.10), 0.40 * smoothstep(0.50, 0.72, grain));
            gloss = 0.30 * (1.0 - bevel);
        } else if (part == BODY) {
            // Its belly, in pale plates.
            vec2 q = vec2(vTint.y * 3.2, abs(vTint.z));
            float seam = min(abs(fract(q.x) - 0.5), abs(q.y));
            base = mix(vec3(0.40, 0.31, 0.15), vec3(0.74, 0.62, 0.36), smoothstep(0.0, 0.05, seam)) * (0.70 + 0.60 * grain);
        } else {
            // Dark plates in pale skin: large ones on the head and the front
            // edge of the flippers, small ones elsewhere.
            bool limb = part == LIMB;
            float large = limb ? smoothstep(-0.2, 0.7, vTint.y) : smoothstep(0.55, 0.25, vTint.y);
            vec2 q = limb ? vec2(vTint.y * 2.6, vTint.z * 13.0) * mix(1.6, 1.0, large) : vec2(vTint.y * 13.0, atan(vTint.w, abs(vTint.z)) * 2.4);
            vec2 cell = floor(q), f = fract(q);
            float one = 9.0, two = 9.0;
            for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
                vec2 g = vec2(i, j);
                float d = length(g + 0.5 + 0.62 * (hash2(cell + g) - 0.5) - f);
                if (d < one) { two = one; one = d; } else two = min(two, d);
            }
            float seam = two - one, soft = fwidth(seam) + 0.02;
            vec3 dark = mix(vec3(0.115, 0.080, 0.035), vec3(0.200, 0.150, 0.060), hash(cell + 3.0));
            base = mix(vec3(0.76, 0.68, 0.42), dark, smoothstep(0.06, 0.12 + soft, seam));
            // Paler beneath.
            float below = limb ? smoothstep(0.0, -0.5, vFaces.z) : smoothstep(-0.25, -0.65, vTint.w);
            base = mix(base, vec3(0.70, 0.60, 0.36), below * (limb ? 0.72 : 0.92));
            if (!limb) {
                // The beak and the line of the mouth.
                float beak = smoothstep(0.085, 0.060, vTint.y);
                base = mix(base, vec3(0.50, 0.40, 0.20), beak);
                float mouth = vOn.z + 0.030 - 0.10 * (0.775 - vOn.x);
                base *= 1.0 - 0.75 * smoothstep(0.0045, 0.0015, abs(mouth)) * smoothstep(0.655, 0.670, vOn.x);
            }
            n = normalize(n + 0.10 * smoothstep(0.25, 0.0, seam) * vec3(f - 0.5, 0.0));
            gloss = 0.05;
        }
    } else if (uKind == MANTA) {
        base = vec3(0.030, 0.042, 0.058);
        if (part == 0.0) {
            float shoulder = smoothstep(0.17, 0.05, abs(abs(vTint.y) - 0.24 - 0.10 * vTint.z)) * smoothstep(0.52, 0.22, vTint.z) * step(0.10, abs(vTint.y));
            if (vFaces.z > -0.05) base = mix(base * (0.7 + 0.8 * block(vOn * 1.4).g), vec3(0.42, 0.48, 0.52), 0.70 * smoothstep(0.15, 0.95, shoulder + 0.7 * (block(vOn * 2.2).g - 0.45)));
            else {
                base = mix(vec3(0.80, 0.84, 0.84), base, smoothstep(0.50, 0.95, vTint.w + 0.25 * smoothstep(0.7, 1.0, vTint.z)));
                for (int i = 0; i < 5; i++) base *= 1.0 - 0.7 * bar(vTint.z, 0.26 + 0.045 * float(i), 0.008) * bar(abs(vTint.y), 0.12, 0.055);
            }
        }
        gloss = 0.10;
    } else {
        // A jellyfish: from milk white with a breath of pink in it to a deep
        // rose with white frills, and all that lies between.
        float down = vTint.z, a = vTint.y, rim = pow(max(1.0 - abs(dot(n, dir)), 0.0), 1.7);
        vec3 white = vec3(1.00, 0.80, 0.87), pale = vec3(1.00, 0.46, 0.66), rose = vec3(0.98, 0.11, 0.38), wine = vec3(0.66, 0.02, 0.24);
        vec3 body = vOwn < 0.5 ? mix(white, pale, 1.6 * vOwn) : mix(pale, rose, 2.0 * vOwn - 1.0);
        vec3 deep = mix(rose, wine, smoothstep(0.15, 0.95, vOwn)), lace = mix(mix(white, pale, 0.45), mix(pale, rose, 0.45), smoothstep(0.35, 0.75, vOwn));
        float grain = block(vec3(a * 2.0, down * 0.8, vOwn)).g;
        if (part == BELL) {
            // Bands that widen toward the rim, freckles, and a dark hem.
            float band = abs(fract(a * 16.0) - 0.5) * 2.0;
            float bands = smoothstep(0.95 - 0.55 * down, 1.0, band) * smoothstep(0.22, 0.60, down);
            float hem = smoothstep(0.90, 0.97, down);
            base = mix(body, deep, clamp(0.14 + 0.78 * bands + 0.50 * hem, 0.0, 1.0));
            cover = 0.13 + 0.50 * rim + 0.34 * bands + 0.26 * hem + 0.12 * smoothstep(0.52, 0.66, grain);
            // Light catches on the wet dome.
            gloss = 0.9 * pow(max(dot(reflect(dir, n), LIGHT), 0.0), 18.0);
        } else if (part == LINING) {
            // The canals, and the four horseshoes amid them.
            float fine = pow(abs(cos(a * TAU * 16.0 + 0.7 * sin(down * 9.0))), 14.0) * smoothstep(0.30, 0.55, down);
            vec2 q = vec2(down - 0.26, (fract(a * 4.0) - 0.5) * 1.57 * down);
            float shoe = smoothstep(0.045, 0.020, abs(length(q) - 0.095)) * smoothstep(0.075, 0.035, q.x);
            base = mix(mix(body, vec3(1.0, 0.85, 0.90), 0.25), deep * 1.2, 0.8 * shoe);
            cover = 0.07 + 0.20 * rim + 0.20 * fine + 0.55 * shoe;
        } else if (part == FRILL) {
            float side = abs(vTint.w > 0.0 ? vTint.w - 4.0 : vTint.w + 4.0);
            base = mix(lace, deep, 0.42 * smoothstep(0.75, 0.0, side));
            cover = (0.22 + 0.36 * smoothstep(0.45, 1.0, side) + 0.18 * rim + 0.25 * (grain - 0.4)) * smoothstep(0.0, 0.05, down) * (1.0 - 0.75 * down);
        } else {
            base = mix(lace, deep, 0.35 * (1.0 - down));
            cover = 0.52 * (1.0 - 0.80 * down);
        }
#ifndef MADE
        // The water is brighter here, and they would be lost in it.
        cover *= 1.35;
#endif
        cover = clamp(cover, 0.0, 0.95);
        // It holds the light it is in, most of all what comes from behind it.
        vec3 light = base * (vec3(0.70, 0.86, 0.96) + 0.60 * waves + 0.45 * pow(max(dot(dir, LIGHT), 0.0), 2.0) + 0.25 * max(n.z, 0.0));
        light += gloss * vec3(0.8, 1.0, 1.0);
        float far = length(off), left = exp(-far * 0.05);
        cover *= left;
#ifndef MADE
        oColor = vec4(shown(watery(light, off)) * cover, cover);
#elif defined(CLEAR)
        // The water takes the red first, and with that all their color: some
        // of it is given back.
        vec3 lost = left_after(far);
        light *= pow(max(lost.g, lost.b) / max(lost, 0.02), vec3(0.90));
        oColor = vec4(through_water(light * uGlow, dir, far, vAt.z) * cover, cover);
#endif
        return;
    }
#ifdef MADE
#ifndef CLEAR
    // Silver plates lie in the skin of most fish, which mirror the water
    // around them; those of the bright ones less so.
    float plates = part == EYE ? 1.0 : uKind < SHARK && part == BODY ? 0.22 + 0.9 * gloss : 0.5 * gloss;
    vec3 still = normalize(vStill);
    if (dot(still, normalize(vRest - uEye)) > 0.0) still = -still;
    oBase = vec4(max(base, 0.0), min(through * 1.25, 0.95));
    oFaces = vec4(n, part == OAR || part == FIN || part == TAIL ? 0.95 : 1.0);
    oGlow = vec4(moved(vIs, vWas), folded(still));
    oPlace = vec4(vRest, SHINY + 0.45 * clamp(plates, 0.0, 1.0));
#endif
#else
    float faces = max(dot(n, LIGHT), 0.0);
    // Bright from above and dim from below, as light is down there.
    vec3 light = base * (vec3(1.60, 1.66, 1.48) * faces * (0.50 + 1.25 * waves) + vec3(0.30, 0.47, 0.56) * mix(0.14, 0.95, 0.5 + 0.5 * n.z));
    // What is thin glows with the light on its other side.
    light += base * through * vec3(1.45, 1.52, 1.38) * max(dot(-n, LIGHT), 0.0) * (0.55 + 1.15 * waves);
    float toward = max(-dot(n, dir), 0.0);
    light += base * vec3(0.52, 0.42, 0.37) * toward * toward * exp(-length(off) * 0.10);
    // The sand throws some back up.
    light += base * vec3(0.10, 0.14, 0.14) * max(-n.z, 0.0);
    vec3 way = reflect(dir, n);
    float skim = pow(max(1.0 - toward, 0.0), 3.0);
    light += gloss * (blue(way) * (0.12 + 1.1 * skim) + vec3(1.3, 1.5, 1.4) * pow(max(dot(way, LIGHT), 0.0), part == EYE ? 60.0 : 20.0) * (0.5 + 0.9 * waves));
    oColor = vec4(shown(watery(light, off)), 1.0);
#endif
}
