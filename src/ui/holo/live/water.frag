// The water: what lies under it, bent and colored by the way through it,
// what it mirrors, the sun's path, and foam where it meets the sand.
in vec3 vAt;
in vec4 vScreen;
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

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    float cosine = max(-dir.z, 0.001);
    // As wide as a pixel is on the water, and as long.
    float pixel = uPixel * far * mix(1.0, 1.0 / cosine, 0.35);

    float deep = vAt.z - bed(vAt.xy);
    float calm = smoothstep(0.0, 1.2, deep);
    float lost = 0.00035;
    vec2 slope = ripples(vAt.xy, vec2(0.9, 0.6), 47.0, 0.022, pixel, lost)
               + ripples(vAt.xy, vec2(0.7, 0.2), 11.0, 0.034, pixel, lost)
               + ripples(vAt.xy, vec2(0.50, 0.30), 3.1, 0.050, pixel, lost)
               + ripples(vAt.xy, vec2(-0.32, 0.41), 1.15, 0.055, pixel, lost)
               + ripples(vAt.xy, vec2(0.24, -0.30), 0.43, 0.055, pixel, lost)
               + ripples(vAt.xy, vec2(-0.15, -0.17), 0.17, 0.045, pixel, lost);
    slope *= 0.35 + 0.65 * calm;
    vec3 n = normalize(vec3(-slope, 1.0));

    vec2 screen = vScreen.xy / vScreen.w * 0.5 + 0.5;
    // Down through it: the slope of the surface moves what is seen below.
    vec2 bent = screen + vec2(slope.x, slope.y * cosine) * -0.42 * min(deep, 3.0) / far * vec2(1.0 / uPixel) * 0.0012;
    vec4 under = texture(uBottom, clamp(bent, 0.002, 0.998));
    float d = 8.0 * (1.0 - under.a) * (1.0 - under.a);
    if (d < 0.02) {
        under = texture(uBottom, screen);
        d = 8.0 * (1.0 - under.a) * (1.0 - under.a);
    }
    vec3 bottom = under.rgb * under.rgb * 2.0;
    float steep = sqrt(1.0 - (1.0 - cosine * cosine) / 1.777);
    float way = d / steep + 1.1 * d;
    const vec3 TAKES = vec3(0.52, 0.060, 0.050);
    vec3 light = bottom * exp(-way * TAKES) * 1.45;
    light += vec3(0.001, 0.330, 0.430) * (1.0 - exp(-way * 0.095));

    // Seen low, ripples turn toward the eye, and mirror less than a flat
    // sheet would.
    float facing = dot(-dir, n) + 0.55 * sqrt(lost);
    facing = 0.5 * (facing + sqrt(facing * facing + 0.020));
    facing = clamp(max(facing, 0.8 * cosine), 0.0, 1.0);
    float mirrors = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    mirrors = min(mirrors, 0.80);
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

    // Foam: a lip where the water ends, and lace that trails off behind the
    // waves that come in.
    float lace = texture(uBlock, vec3(vAt.xy / 1.9, 0.06 * uSecs)).r;
    float finer = texture(uBlock, vec3(vAt.xy / 0.55 + 0.1 * uSecs, 0.3)).g;
    float net = 0.62 * lace + 0.38 * finer;
    float lip = 1.0 - smoothstep(0.025, 0.125, deep + 0.11 * (net - 0.5));
    float come = fract(deep * 1.55 + 0.105 * uSecs + 0.25 * texture(uBlock, vec3(vAt.xy / 16.0, 0.4)).a);
    float roll = smoothstep(0.80, 0.985, come) * (1.0 - smoothstep(0.985, 1.0, come));
    float trail = roll * (1.0 - smoothstep(0.15, 1.0, deep)) * smoothstep(0.38, 0.62, net);
    float foam = clamp(max(lip * smoothstep(0.18, 0.50, net), 1.0 * trail), 0.0, 1.0);
    foam *= exp(-far / 170.0);
    light = mix(light, vec3(0.98, 0.95, 0.93) * (vec3(1.05, 0.86, 0.86) + SUNLIGHT * 0.16), 0.92 * foam);

    light = airy(light, off, 6500.0);
    float there = smoothstep(0.0, 0.035, deep);
    there = max(there, foam * smoothstep(-0.004, 0.006, deep));
    oColor = vec4(shown(light), 1.0) * there;
}
