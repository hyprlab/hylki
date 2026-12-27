// The bed under water, in the light that comes down through the waves. How
// deep it lies goes with it: light.frag puts the water over it.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vOwn;
in float vHue;
uniform vec3 uEye;
uniform float uPixel;
uniform highp sampler3D uBlock;
uniform highp sampler2DArray uSkins;
uniform highp sampler2D uNet;
uniform highp sampler2D uDark; // below which height the reef keeps the light off
uniform vec4 uWedge;
uniform vec3 uDown;
out vec4 oColor;

// See garden.rs.
const int MAZE = 1, LOBES = 2, BRANCHES = 3, PLATE = 4, WHORL = 5, ROCK_ = 6;

// The colors of living coral: where it is old, over most of it, and where it
// still grows. Browner than one remembers.
void living(int hue, out vec3 old, out vec3 most, out vec3 young) {
    if (hue < 1) { old = vec3(0.070, 0.042, 0.018); most = vec3(0.330, 0.205, 0.088); young = vec3(0.760, 0.600, 0.370); }
    else if (hue < 2) { old = vec3(0.040, 0.050, 0.018); most = vec3(0.225, 0.215, 0.072); young = vec3(0.560, 0.560, 0.260); }
    else if (hue < 3) { old = vec3(0.060, 0.035, 0.085); most = vec3(0.290, 0.180, 0.350); young = vec3(0.720, 0.600, 0.800); }
    else if (hue < 4) { old = vec3(0.120, 0.035, 0.045); most = vec3(0.520, 0.215, 0.230); young = vec3(0.880, 0.620, 0.600); }
    else if (hue < 5) { old = vec3(0.030, 0.048, 0.110); most = vec3(0.140, 0.220, 0.440); young = vec3(0.520, 0.680, 0.840); }
    else if (hue < 6) { old = vec3(0.110, 0.040, 0.014); most = vec3(0.470, 0.195, 0.060); young = vec3(0.820, 0.570, 0.320); }
    else if (hue < 7) { old = vec3(0.110, 0.085, 0.052); most = vec3(0.470, 0.380, 0.240); young = vec3(0.820, 0.760, 0.620); }
    else { old = vec3(0.040, 0.037, 0.030); most = vec3(0.200, 0.165, 0.112); young = vec3(0.380, 0.330, 0.250); }
}

vec4 noise_(vec3 p) {
    return texture(uBlock, p);
}

// What rock is under all that grows on it: turf, crusts of pink and lime.
vec3 rock(vec3 p, out float high) {
    float wide = noise_(p / 5.3).b, mid = noise_(p / 1.7 + 0.3).a, fine = noise_(p / 0.62).g;
    vec3 c = mix(vec3(0.055, 0.052, 0.028), vec3(0.215, 0.165, 0.085), clamp(0.5 + 2.2 * (mid - 0.5) + 0.9 * (fine - 0.45), 0.0, 1.0));
    c = mix(c, vec3(0.340, 0.170, 0.195), 0.70 * smoothstep(0.55, 0.62, noise_(p / 2.1 + 0.6).b + 0.16 * (fine - 0.5)));
    c = mix(c, vec3(0.180, 0.190, 0.055), 0.70 * smoothstep(0.54, 0.62, noise_(p / 2.7 + 0.1).a + 0.16 * (fine - 0.5)));
    c = mix(c, vec3(0.440, 0.370, 0.260), 0.60 * smoothstep(0.58, 0.66, wide + 0.22 * (fine - 0.5)));
    high = fine;
    return c * (0.50 + 1.0 * fine);
}

// Below which height it is dark there.
float dark(vec2 p) {
    vec2 at = vec2(0.5 + 0.5 * p.x / (uWedge.z * (p.y + uWedge.w)), (p.y - uWedge.x) / uWedge.y);
    if (abs(at.x - 0.5) > 0.499 || at.y < 0.0 || at.y > 1.0) return -9.0;
    return textureLod(uDark, vec2(at.x, pow(at.y, 1.0 / 1.8)), 0.0).r;
}

void main() {
    // Also what of the rock lies under the sand.
    if (vAt.z > 0.40 || vHue < 0.0 && vTint.y > 5.5 && vTint.w < 0.02) discard;
    vec3 off = uEye - vAt, n = normalize(vFaces);
    float far = length(off), pixel = uPixel * far;
    if (vHue >= 0.0 && dot(n, off) < 0.0) n = -n;
    int how = int(vTint.y + 0.5);
    float fine = noise_(vAt / 1.3).g, open = 1.0, lean = 0.0;
    vec3 base;
    if (vHue < 0.0 && how != ROCK_) {
        // Coral sand, drawn into ripples, with crumbs of what has broken off
        // gathered between them.
        float lie = noise_(vec3(vAt.xy / 14.0, 0.3)).b, some = smoothstep(0.08, -0.35, vAt.z);
        vec4 ripple = texture(uSkins, vec3((vAt.xy * mat2(0.94, 0.34, -0.34, 0.94) + 0.9 * lie) / 2.6, RIPPLE));
        base = mix(vec3(0.570, 0.480, 0.355), vec3(0.760, 0.690, 0.560), clamp(0.55 + 0.7 * (ripple.r - 0.5) * some + 0.7 * (fine - 0.5), 0.0, 1.0));
        base *= 0.84 + 0.32 * noise_(vec3(vAt.xy / 31.0, 0.8)).b;
        n = normalize(n - vec3((ripple.gb * 2.0 - 1.0) * 0.30 * some, 0.0));
        float crumbs = smoothstep(0.58, 0.70, noise_(vec3(vAt.xy / 0.9, 0.2)).g + 0.35 * (lie - 0.5)) * some;
        base = mix(base, vec3(0.250, 0.205, 0.140), 0.55 * crumbs);
    } else if (vHue < 0.0 || vHue >= 7.0) {
        float high;
        base = rock(vAt, high);
        open = vHue < 0.0 ? 1.0 : 0.4 + 0.6 * vTint.x;
        lean = 1.0;
    } else {
        vec3 old, most, young;
        living(int(vHue), old, most, young);
        float tone = fract(vHue), grain = noise_(vOwn / 0.31).g, grows = vTint.w;
        // A colony is not one color all over.
        most *= mix(vec3(0.72, 0.80, 0.90), vec3(1.22, 1.10, 0.95), tone) * (0.62 + 0.80 * noise_(vOwn / 1.1).b);
        open = vTint.x;
        lean = 0.35;
        if (how == MAZE) {
            // Ridges that wind about each other.
            float line = abs(sin(46.0 * noise_(vOwn / 1.55).b + 21.0 * noise_(vOwn / 0.80 + 0.4).a));
            base = mix(old * 1.5, mix(most, young, 0.22), mix(0.62, smoothstep(0.10, 0.75, line), 1.0 - smoothstep(0.012, 0.040, pixel)));
        } else if (how == LOBES) {
            float pores = noise_(vOwn / 0.12).g;
            base = mix(most, young, 0.45 * grows) * (0.60 + 0.42 * grain + 0.36 * mix(0.5, pores, 1.0 - smoothstep(0.008, 0.03, pixel)));
            base = mix(base, young * 0.8, 0.45 * smoothstep(0.60, 0.66, noise_(vOwn / 1.9 + 0.2).a + 0.10 * grain));
        } else if (how == PLATE) {
            float ring = 0.5 + 0.5 * sin(vTint.z * 34.0 + 5.0 * noise_(vOwn / 0.7).b);
            base = mix(most * (0.62 + 0.30 * ring), young, clamp(grows, 0.0, 1.0)) * (0.70 + 0.6 * grain);
        } else if (how == WHORL) {
            base = mix(most * (0.75 + 0.25 * sin(vTint.z * 26.0)), young, 0.9 * grows);
        } else {
            base = mix(mix(old * 1.6, most, smoothstep(0.15, 0.75, open)), young, 0.92 * grows);
        }
        base = mix(old, base, 0.25 + 0.75 * open);
        // Weed on what has died of it.
        base = mix(base, vec3(0.090, 0.085, 0.034) * (0.6 + grain), 0.75 * smoothstep(0.56, 0.68, noise_(vAt / 2.3 + 0.5).b + 0.25 * (grain - 0.5)));
    }
    // Rough all over, as far as one can see that.
    if (lean > 0.0) {
        float left = lean * (1.0 - smoothstep(0.02, 0.09, pixel));
        n = normalize(n + left * 1.6 * (noise_(vAt / 0.9).gag - 0.47));
        n = normalize(n + left * 1.0 * (noise_(vAt / 0.37).agb - 0.47));
    }

    float deep = max(-vAt.z, 0.0);
    vec2 on = (vAt.xy - uDown.xy / uDown.z * vAt.z) / TILES.y;
    // Drawn together best at one depth, and gone in the shallowest and far
    // down.
    float net = textureLod(uNet, on, 0.3 + (deep < 0.6 ? 1.0 : 1.7) * abs(deep - 0.6) + log2(max(pixel / 0.013, 1.0))).r;
    net = mix(1.0, net, smoothstep(-0.30, 0.30, -vAt.z) * 0.92);
    float under = dark(vAt.xy) - vAt.z;
    float lit = 1.0 - smoothstep(-0.02, 0.16, under);
    // Down between them little light comes from the sides either.
    float shut = 1.0 - 0.72 * smoothstep(-0.05, 0.75, under);
    float faces = max(dot(n, uDown), 0.0);
    if (vHue >= 0.0 && how != LOBES && how != MAZE) faces = 0.35 + 0.65 * faces;
    // So low a sun is mostly mirrored: less of it gets down than of the sky.
    vec3 beam = SUNBEAM * SUN.z * vec3(0.80, 0.86, 0.95) * 1.75;
    vec3 light = beam * faces / uDown.z * lit * net + SKYFALL * vec3(1.0, 1.10, 1.12) * 3.14159 * (0.50 + 0.50 * n.z) * shut * (0.30 + 0.70 * open);
    // The way down through the water takes its part before the way up does.
    light *= exp(-deep * vec3(0.300, 0.052, 0.045));
    oColor = vec4(base * light / 3.14159, deep);
}
