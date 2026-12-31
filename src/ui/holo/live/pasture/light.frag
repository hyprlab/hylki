// The light, now that it is known what gets to each point: the sun on blades
// and petals and through them, what falls from the sky, and the air between.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform highp sampler2D uField;
uniform vec3 uLies;
uniform vec3 uEye;
uniform float uSecs;
out vec4 oColor;

const float PI = 3.14159265;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

// How much of the sun gets past the hills.
float sunny(vec2 p) {
    vec2 q = (p - uLies.xy) / uLies.z, edge = abs(q - 0.5), at = q * vec2(textureSize(uField, 0)) - 0.5, low = floor(at), f = at - low;
    ivec2 i = ivec2(low), most = textureSize(uField, 0) - 1;
    #define LIT(x, y) texelFetch(uField, clamp(i + ivec2(x, y), ivec2(0), most), 0).a
    float lit = mix(mix(LIT(0, 0), LIT(1, 0), f.x), mix(LIT(0, 1), LIT(1, 1), f.x), f.y);
    return mix(lit, 1.0, smoothstep(0.46, 0.495, max(edge.x, edge.y)));
}

vec3 disc(vec3 dir, float covers) {
    return vec3(60.0, 54.0, 44.0) * smoothstep(0.999880, 0.999940, dot(dir, SUN)) * pow(1.0 - 0.8 * covers, 2.0);
}

// What the butterflies leave of the sun: resolve.frag is told, as nothing
// under a shadow that goes by is to keep it.
float gCast = 1.0;

vec3 lit(ivec2 at, vec4 place, vec3 dir, float far) {
    vec4 base = texelFetch(uBase, at, 0), faces = texelFetch(uFaces, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 n = unfold(faces.xy);
    float gloss = faces.z, through = base.a, open = faces.w, to = dot(n, SUN), toward = max(dot(dir, SUN), 0.0);
    // So far off that no picture from the sun shows its blades: the deeper in
    // the grass, the less gets there.
    bool flies = place.w > 2.0;
    if (flies) {
        // It is gone before any light could be gathered on it.
        sun.r = 1.0;
        light.rgb = mix(vec3(0.115, 0.170, 0.050), lofty(vec3(n.xy, abs(n.z))), 0.5 + 0.5 * n.z);
        sun.gba = lofty(normalize(reflect(dir, n) + vec3(0.0, 0.0, 0.6)));
    }
    float deep = smoothstep(48.0, 80.0, far) * step(far, 1200.0);
    vec3 beam = SUNBEAM * sun.r * mix(1.0, 0.20 + 0.80 * open, deep);
    beam *= far < 1200.0 ? sunny(place.xy) * cloudless(place.xy, uSecs) : cloudless(place.xy * 0.24 + 900.0, uSecs);
    if (far < 16.0) gCast = past_birds(place.xyz, 0.0022, 6.2831853 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))));
    beam *= gCast;
    vec3 thin = through_leaf(base.rgb, base.g > base.r * 1.12 && base.g > base.b * 1.6) * through;
    // Light that goes through a blade is thrown on ahead: seen against the
    // sun they glow.
    vec3 c = beam / PI * (base.rgb * max(to, 0.0) * (1.0 - 0.28 * through) + thin * max(-to, 0.0) * (0.62 + 0.55 * pow(toward, 3.0)));
    c += beam / PI * thin * 0.13 * (1.0 - abs(to));
    vec3 pits = pow(vec3(max(open, 0.0)), 1.0 / (1.0 + 2.0 * base.rgb));
    c += light.rgb * (base.rgb * mix(vec3(1.0), pits, 0.55) + thin * 0.32);
    if (gloss > 0.0) {
        float rough = mix(0.62, 0.24, gloss), a = rough * rough, facing = clamp(-dot(n, dir), 0.02, 1.0);
        vec3 half_ = normalize(SUN - dir);
        float nh = max(dot(n, half_), 0.0), d = nh * nh * (a * a - 1.0) + 1.0, vh = max(dot(half_, -dir), 0.0), k = a * 0.5, near = max(to, 0.0);
        float shine = a * a / (PI * d * d) * (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * 0.25 / ((near * (1.0 - k) + k) * (facing * (1.0 - k) + k));
        c += beam * near * min(shine, 2.2) * min(gloss * 1.4, 1.0);
        vec3 back = place.w > 1.25 ? sun.gba : light.rgb * 0.9;
        float skim = 0.04 + 0.96 * pow(1.0 - facing, 5.0) * (1.0 - 0.80 * rough);
        c = mix(c, back, skim * gloss * (0.30 + 0.70 * open));
    }
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    vec3 dir = normalize(vDir);
    if (place.w < 0.5) {
        vec4 over = clouds(dir, 0.0);
        oColor = vec4(dome(dir) * (1.0 - over.a) + disc(dir, over.a) + over.rgb, 1.0);
        return;
    }
    vec3 off = place.xyz - uEye;
    float far = length(off);
    dir = off / far;
    oColor = vec4(through_air(lit(at, place, dir, far), dir, far, max(place.z, 0.0)), 1.0);
    // Only now: `lit` is what fills it in.
    oColor.a = gCast;
}
