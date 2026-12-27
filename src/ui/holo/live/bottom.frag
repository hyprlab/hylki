// The bed under water, in the light that comes down through the waves. How
// deep it lies goes with it: 1 at the surface, 0 at eight meters.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // for corals: how open, made like what, how far out, how young
in vec3 vOwn;
in float vHue;
out vec4 oColor;

uniform float uPixel;
uniform highp sampler2D uDark; // below which height the reef keeps the light off
uniform vec4 uWedge;
uniform vec3 uDown;

// See garden.rs.
const int MAZE = 1, LOBES = 2, BRANCHES = 3, PLATE = 4, WHORL = 5, ROCK = 6;

// The colors of living coral: where it is old, over most of it, and where it
// still grows.
void living(float hue, out vec3 old, out vec3 most, out vec3 young) {
    if (hue < 1.0) { old = vec3(0.150, 0.075, 0.022); most = vec3(0.600, 0.370, 0.130); young = vec3(1.00, 0.850, 0.520); }
    else if (hue < 2.0) { old = vec3(0.060, 0.085, 0.022); most = vec3(0.360, 0.355, 0.095); young = vec3(0.820, 0.830, 0.400); }
    else if (hue < 3.0) { old = vec3(0.120, 0.060, 0.210); most = vec3(0.500, 0.320, 0.640); young = vec3(0.940, 0.820, 1.00); }
    else if (hue < 4.0) { old = vec3(0.260, 0.050, 0.090); most = vec3(0.880, 0.330, 0.390); young = vec3(1.00, 0.780, 0.780); }
    else if (hue < 5.0) { old = vec3(0.045, 0.080, 0.200); most = vec3(0.190, 0.360, 0.780); young = vec3(0.620, 0.880, 1.00); }
    else if (hue < 6.0) { old = vec3(0.240, 0.060, 0.015); most = vec3(0.900, 0.310, 0.060); young = vec3(1.00, 0.740, 0.380); }
    else if (hue < 7.0) { old = vec3(0.180, 0.140, 0.085); most = vec3(0.720, 0.610, 0.390); young = vec3(1.00, 0.960, 0.820); }
    else { old = vec3(0.050, 0.047, 0.038); most = vec3(0.260, 0.215, 0.150); young = vec3(0.480, 0.420, 0.320); }
}

vec4 noise_(vec3 p) {
    return texture(uBlock, p);
}

// What rock is under all that grows on it: turf, crusts of pink and lime.
vec3 rock(vec3 p, out float high) {
    float wide = noise_(p / 5.3).b, mid = noise_(p / 1.7 + 0.3).a, fine = noise_(p / 0.62).g;
    vec3 c = mix(vec3(0.080, 0.078, 0.042), vec3(0.300, 0.235, 0.120), clamp(0.5 + 2.2 * (mid - 0.5) + 0.9 * (fine - 0.45), 0.0, 1.0));
    c = mix(c, vec3(0.500, 0.215, 0.290), 0.80 * smoothstep(0.53, 0.60, noise_(p / 2.1 + 0.6).b + 0.16 * (fine - 0.5)));
    c = mix(c, vec3(0.330, 0.360, 0.100), 0.75 * smoothstep(0.54, 0.62, noise_(p / 2.7 + 0.1).a + 0.16 * (fine - 0.5)));
    c = mix(c, vec3(0.560, 0.480, 0.340), 0.70 * smoothstep(0.58, 0.66, wide + 0.22 * (fine - 0.5)));
    high = fine;
    return c * (0.55 + 0.9 * fine);
}

// Below which height it is dark there.
float dark(vec2 p) {
    vec2 at = vec2(0.5 + 0.5 * p.x / (uWedge.z * (p.y + uWedge.w)), (p.y - uWedge.x) / uWedge.y);
    if (abs(at.x - 0.5) > 0.499 || at.y < 0.0 || at.y > 1.0) return -9.0;
    return textureLod(uDark, vec2(at.x, pow(at.y, 1.0 / 1.8)), 0.0).r;
}

void main() {
    // Also what of the rock lies under the sand.
    if (vAt.z > 0.25 || vHue < 0.0 && vTint.y > 5.5 && vTint.w < 0.02) discard;
    vec3 off = uEye - vAt;
    float far = length(off);
    vec3 n = normalize(vFaces);
    // The bed is only seen from above, if at times hardly.
    if (vHue >= 0.0 && dot(n, off) < 0.0) n = -n;
    // How much is left of what is so many meters large.
    float pixel = uPixel * far;
    int how = int(vTint.y + 0.5);
    float fine = noise_(vAt / 1.3).g;
    vec3 base;
    float open = 1.0, lean = 0.0;
    vec3 own = vOwn;
    if (vHue < 0.0 && how != ROCK) {
        // Sand, drawn into ripples.
        float lie = noise_(vec3(vAt.xy / 14.0, 0.3)).b;
        float ripple = sin(vAt.x * 5.0 + 1.6 * vAt.y + 9.0 * lie + 3.0 * noise_(vec3(vAt.xy / 5.0, 0.6)).a);
        base = mix(vec3(0.66, 0.58, 0.43), vec3(0.88, 0.82, 0.67), clamp(0.5 + 0.28 * ripple * smoothstep(190.0, 90.0, far) + 0.6 * (fine - 0.5), 0.0, 1.0));
        base *= 0.86 + 0.28 * noise_(vec3(vAt.xy / 31.0, 0.8)).b;
    } else if (vHue < 0.0 || vHue >= 7.0) {
        float high;
        base = rock(vAt, high);
        open = vHue < 0.0 ? 1.0 : 0.4 + 0.6 * vTint.x;
        lean = 0.9;
    } else {
        vec3 old, most, young;
        living(vHue, old, most, young);
        float tone = fract(vHue), grain = noise_(own / 0.31).g;
        // A colony is not one color all over.
        most *= mix(vec3(0.80, 0.84, 0.90), vec3(1.16, 1.10, 1.0), tone) * (0.72 + 0.60 * noise_(own / 1.1).b);
        float grows = vTint.w;
        open = vTint.x;
        lean = 0.35;
        if (how == MAZE) {
            // Ridges that wind about each other.
            float line = abs(sin(46.0 * noise_(own / 1.55).b + 21.0 * noise_(own / 0.80 + 0.4).a));
            float seen = 1.0 - smoothstep(0.012, 0.040, pixel);
            float groove = mix(0.62, smoothstep(0.10, 0.75, line), seen);
            base = mix(old * 1.5, mix(most, young, 0.22), groove);
        } else if (how == LOBES) {
            // Fine pores, and scars where fish have fed.
            float pores = noise_(own / 0.12).g;
            base = mix(most, young, 0.45 * grows) * (0.60 + 0.42 * grain + 0.36 * mix(0.5, pores, 1.0 - smoothstep(0.008, 0.03, pixel)));
            base = mix(base, young * 0.8, 0.55 * smoothstep(0.60, 0.66, noise_(own / 1.9 + 0.2).a + 0.10 * grain));
        } else if (how == PLATE) {
            // Grown out from the middle, ring by ring.
            float ring = 0.5 + 0.5 * sin(vTint.z * 34.0 + 5.0 * noise_(own / 0.7).b);
            base = mix(most * (0.62 + 0.30 * ring), young, clamp(grows, 0.0, 1.0)) * (0.70 + 0.6 * grain);
        } else if (how == WHORL) {
            base = mix(most * (0.75 + 0.25 * sin(vTint.z * 26.0)), young, 0.9 * grows);
        } else {
            base = mix(mix(old * 1.6, most, smoothstep(0.15, 0.75, open)), young, 0.92 * grows);
        }
        base = mix(old, base, 0.30 + 0.70 * open);
        // The water takes some of the color again.
        base = max(mix(vec3(dot(base, vec3(0.3, 0.6, 0.1))), base, 1.22) * vec3(1.22, 1.06, 1.04), 0.0);
    }
    // Rough all over, as far as one can see that.
    if (lean > 0.0) {
        float left = lean * (1.0 - smoothstep(0.02, 0.09, pixel));
        n = normalize(n + left * 1.6 * (noise_(vAt / 0.9).gag - 0.47));
        n = normalize(n + left * 1.0 * (noise_(vAt / 0.37).agb - 0.47));
    }

    float deep = clamp(-vAt.z / 8.0, 0.0, 1.0);
    vec2 on = vAt.xy - uDown.xy / uDown.z * vAt.z;
    float caught = net(mod(on * 1.15, TAU) - 250.0, 0.55 * uSecs + 23.0);
    caught *= smoothstep(0.0, 0.05, deep) * (1.0 - 0.6 * smoothstep(0.1, 0.7, deep));
    float under = dark(vAt.xy) - vAt.z;
    float lit = 1.0 - smoothstep(-0.02, 0.16, under);
    // Down between them little light comes from the sides either.
    float shut = 1.0 - 0.62 * smoothstep(-0.05, 0.75, under);
    float faces = max(dot(n, uDown), 0.0);
    if (vHue >= 0.0 && how != LOBES && how != MAZE) faces = 0.35 + 0.65 * faces;
    vec3 light = vec3(1.18, 1.05, 0.90) * faces * lit * (0.72 + 1.15 * min(caught, 1.6)) + vec3(0.36, 0.48, 0.52) * (0.55 + 0.45 * n.z) * shut * (0.35 + 0.65 * open);
    oColor = vec4(sqrt(clamp(base * light * 0.5, 0.0, 1.0)), 1.0 - sqrt(deep));
}
