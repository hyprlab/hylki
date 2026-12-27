// The water: what lies under it, bent and colored by the way through it,
// what it mirrors, the sun's path, and foam where it meets the sand.
in vec3 vAt;
in vec4 vScreen;
in vec2 vShore;
out vec4 oColor;

uniform highp sampler2D uBottom;
uniform highp sampler2D uMirror;
uniform float uPixel;
uniform mat4 uSee;

// Ripples of one size, as slopes, and gone where they are finer than a
// pixel: what they did to the light is then left to `lost`.
vec2 ripples(vec2 p, vec2 drift, float size, float steep, float pixel, inout float lost) {
    float seen = 1.0 - smoothstep(0.10, 0.42, pixel / size);
    lost += steep * steep * (1.0 - seen * seen) * 0.5;
    vec3 at = vec3((p + drift * uSecs) / (size * 3.0), 0.05 * uSecs / size + size);
    const float E = 0.035;
    vec2 d = vec2(texture(uBlock, at + vec3(E, 0.0, 0.0)).b - texture(uBlock, at - vec3(E, 0.0, 0.0)).b,
                  texture(uBlock, at + vec3(0.0, E, 0.0)).b - texture(uBlock, at - vec3(0.0, E, 0.0)).b);
    return d / (2.0 * E) * 0.32 * steep * seen;
}

// How large a wave is so far off the shore: it rises as the bottom does, and
// falls over just before the sand.
float grows(float o) {
    return 0.020 + 0.190 * smoothstep(18.0, 3.6, o) * smoothstep(-0.4, 2.6, o);
}

// Where the one next there is: before 0 its steep front, after it its back.
vec2 wave_at(float o, float y) {
    float at = uSecs / ROUND + o / APART + lag(y) + 0.020 * sin(0.9 * y + 0.5 * o);
    float k = floor(at + 0.5);
    return vec2(k, at - k);
}

float swell(float o, float y) {
    vec2 w = wave_at(o, y);
    float r = w.y / (w.y < 0.0 ? 0.032 : 0.115);
    return grows(o) * strength(w.x, y) * exp(-r * r);
}

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    float cosine = max(-dir.z, 0.001);
    // As wide as a pixel is on the water, and as long.
    float pixel = uPixel * far * mix(1.0, 1.0 / cosine, 0.35);

    float o = vShore.x, y = vAt.y;
    bool shallows = o < 24.0 && far < 260.0;
    float heave = shallows ? swell(o, y) : 0.0, steep_ = 0.0;
    float deep = vAt.z + heave - bed(vAt.xy);
    float calm = smoothstep(0.0, 1.2, deep);
    float lost = 0.00035;
    vec2 slope = ripples(vAt.xy, vec2(0.9, 0.6), 47.0, 0.022, pixel, lost)
               + ripples(vAt.xy, vec2(0.7, 0.2), 11.0, 0.034, pixel, lost)
               + ripples(vAt.xy, vec2(0.50, 0.30), 3.1, 0.050, pixel, lost)
               + ripples(vAt.xy, vec2(-0.32, 0.41), 1.15, 0.055, pixel, lost)
               + ripples(vAt.xy, vec2(0.24, -0.30), 0.43, 0.055, pixel, lost)
               + ripples(vAt.xy, vec2(-0.15, -0.17), 0.17, 0.045, pixel, lost);
    slope *= 0.35 + 0.65 * calm;
    if (shallows) {
        float e = 0.04 + 0.0015 * far;
        steep_ = (swell(o + e, y) - swell(o - e, y)) / (2.0 * e) * exp(-far / 120.0);
        slope += steep_ * vec2(0.86, -0.86 * vShore.y);
    }
    vec3 n = normalize(vec3(-slope, 1.0));

    vec2 screen = vScreen.xy / vScreen.w * 0.5 + 0.5;
    // Down through it: the slope of the surface moves what is seen below.
    // By a quarter of the slope for each meter of depth, however large the
    // window is.
    vec2 size = vec2(textureSize(uBottom, 0));
    vec2 bent = screen - vec2(slope.x, slope.y * cosine) * 0.25 * min(deep, 3.0) / (far * uPixel * size);
    vec4 under = texture(uBottom, clamp(bent, 0.002, 0.998));
    float d = 8.0 * (1.0 - under.a) * (1.0 - under.a);
    if (d < 0.02) {
        under = texture(uBottom, screen);
        d = 8.0 * (1.0 - under.a) * (1.0 - under.a);
    }
    vec3 bottom = under.rgb * under.rgb * 2.0;
    // Water bends a low look at it steeply down: far out one sees the sand
    // right below, not the slope that lies in the line of sight.
    float down = crowns(far);
    d = mix(d, clamp(deep, 0.0, 8.0), down);
    bottom = mix(bottom, vec3(0.50, 0.50, 0.40), down);
    // Under the last of the water the sand is as wet as beside it.
    bottom *= mix(vec3(0.50, 0.42, 0.38), vec3(1.0), smoothstep(0.0, 0.55, deep));
    // So deep down nothing more is seen of it, and so not where it ends.
    bottom *= smoothstep(7.9, 5.6, d);
    float steep = sqrt(1.0 - (1.0 - cosine * cosine) / 1.777);
    float way = d / steep + 1.1 * d;
    const vec3 TAKES = vec3(0.35, 0.060, 0.055);
    vec3 light = bottom * exp(-way * TAKES) * 1.45;
    light += vec3(0.001, 0.330, 0.430) * (1.0 - exp(-pow(way * 0.100, 1.35)));

    // Seen low, ripples turn toward the eye, and mirror less than a flat
    // sheet would.
    float facing = dot(-dir, n) + 0.55 * sqrt(lost);
    facing = 0.5 * (facing + sqrt(facing * facing + 0.020));
    facing = clamp(max(facing, 0.8 * cosine), 0.0, 1.0);
    float mirrors = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    // Near by one looks into it, as through a filter for a lens.
    mirrors = min(mirrors, 0.80) * mix(0.36, 1.0, smoothstep(16.0, 105.0, far));
    vec3 r = reflect(dir, normalize(vec3(-slope * 0.8, 1.0)));
    r.z = abs(r.z) + 0.6 * sqrt(lost);
    r = normalize(r);
    vec4 c = clouds(r);
    vec3 above = sky(r) * (1.0 - c.a) + c.rgb;
    vec2 flipped = screen + vec2(slope.x * 0.55, slope.y * 0.85) * 0.34;
    vec4 stands = textureLod(uMirror, clamp(flipped, 0.002, 0.998), 0.8);
    // Kept as it is shown: taken back to light, near enough.
    above = mix(above, stands.rgb * stands.rgb * 1.1, stands.a);
    light = mix(light, above, mirrors);

    // The front of a wave stands against the light, which comes through it
    // green, and its top is where it is thinnest.
    float front = clamp(steep_ * 2.6, 0.0, 1.0);
    light = mix(light, vec3(0.075, 0.40, 0.37) * (0.55 + 3.4 * heave), 0.72 * front);
    light += vec3(0.50, 0.40, 0.34) * clamp(-steep_ * 1.6, 0.0, 0.5) * smoothstep(0.02, 0.10, heave);

    // The sun in every ripple that leans the right way.
    vec3 h = normalize(uSun - dir);
    vec2 lean = h.xy / h.z - n.xy / n.z;
    // Leaning along the line of sight counts for less than across it.
    vec2 ahead = normalize(dir.xy);
    lean = vec2(dot(lean, ahead) * 0.62, dot(lean, vec2(ahead.y, -ahead.x)));
    float wide = lost * 1.6 + 0.0022;
    float glints = exp(-dot(lean, lean) / (2.0 * wide)) / (TAU * wide);
    glints *= 0.75;
    vec4 before = clouds(uSun);
    light += SUNLIGHT * glints * 0.026 * (1.0 - 0.8 * before.a) * (1.0 - stands.a);

    // Foam: on a wave from where it falls over, trailing off behind it, and
    // as the edge of what runs up the sand.
    vec2 foam = vec2(0.0);
    float edge_ = 0.0;
    if (shallows && far < 190.0) {
        vec2 w = wave_at(o, y), now = turn_of(y);
        float rough_ = texture(uBlock, vec3(vAt.xy / 3.1, 0.02 * uSecs)).g - 0.45;
        float falls = smoothstep(5.4, 2.4, o + 5.0 * rough_ - 2.2 * (strength(w.x, y) - 0.6));
        float top = falls * smoothstep(-0.040, -0.010, w.y) * smoothstep(0.050, 0.006, w.y + 0.09 * rough_);
        float behind = falls * step(0.0, w.y) * exp(-w.y * 7.0) * 0.60;
        // The sheet that runs up carries its foam before it.
        float up = smoothstep(UP + 0.08, UP - 0.12, now.y);
        edge_ = smoothstep(0.050, 0.004, deep + 0.045 * rough_) * smoothstep(0.02, 0.10, now.y);
        float sheet = smoothstep(1.6, -0.4, o) * (0.62 * exp(-now.y * 2.6));
        float cover = max(max(top, behind), max(edge_ * mix(0.34, 0.98, up), sheet));
        foam = foam_at(vAt.xy + vec2(0.0, 0.10 * o), cover, smoothstep(26.0, 14.0, far)) * exp(-far / 170.0);
        foam.y = max(foam.y, 0.85 * top * foam.x);
        // Where it falls it is thick, and throws a shadow of its own.
        light *= 1.0 - 0.30 * top * smoothstep(0.0, -0.045, w.y);
    }
    float thick = 0.84 + 0.35 * texture(uBlock, vec3(vAt.xy / 0.7, 0.05 * uSecs)).g;
    light = mix(light, foam_light(foam.y, 1.0) * thick, 0.92 * foam.x);

    light = airy(light, off, 6500.0);
    float there = smoothstep(0.0, 0.022, deep);
    there = max(there, foam.x * smoothstep(-0.004, 0.004, deep));
    oColor = vec4(shown(light), 1.0) * there;
}
