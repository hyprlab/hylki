// The same as rays.comp finds, for cards that do not trace rays: the sun by a
// picture taken from it, the light all around by what the picture itself shows
// to be in its way, and the brook by the picture before.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uFaces;
uniform highp sampler2D uBase;
uniform highp sampler2D uShade;
uniform highp sampler2D uWas;
uniform highp sampler2DArray uRoof;
uniform mat4 uFromSun;
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec2 uSize;
uniform float uSecs;
uniform float uTurn;
uniform float uBright;
uniform float uRain;
uniform float uFresh;
uniform int uMany;       // how often it looks, each picture
ON(0) out vec4 oBase;
ON(1) out vec4 oFaces;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

vec2 pick(float which) {
    vec2 p = gl_FragCoord.xy + 37.0 * which;
    float a = fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
    float b = fract(52.9829189 * fract(dot(p.yx + 71.0, vec2(0.06711056, 0.00583715))));
    return fract(vec2(a, b) + (uTurn + 17.0 * which) * vec2(0.7548776662, 0.5698402910));
}

vec2 as_sun(vec3 p) {
    return (uFromSun * vec4(p, 1.0)).xy * 0.5 + 0.5;
}

// Where a place is in the picture, and whether.
bool shown(vec3 p, out vec2 at) {
    vec4 c = uSee * vec4(p, 1.0);
    at = c.xy / c.w * 0.5 + 0.5;
    return c.w > 0.1 && all(greaterThan(at, vec2(0.0))) && all(lessThan(at, vec2(1.0)));
}

// What the brook mirrors, as far as the picture has it.
vec3 mirrored_(vec3 from, vec3 way) {
    vec3 c = beyond(way, uBright);
    float t = 0.05, step_ = 0.09, shift = pick(4.0).x;
    for (int i = 0; i < 26; i++) {
        vec3 p = from + way * (t + step_ * shift);
        vec2 at;
        if (!shown(p, at)) break;
        vec4 is = textureLod(uPlace, at, 0.0);
        float gap = length(p - uEye) - length(is.xyz - uEye);
        if (is.w > 0.5 && gap > 0.0 && gap < step_ * 1.6 + 0.10) {
            float edge = smoothstep(0.0, 0.06, min(min(at.x, 1.0 - at.x), 1.0 - at.y));
            return mix(c, textureLod(uWas, at, 0.0).rgb, edge * (1.0 - uFresh));
        }
        t += step_;
        step_ *= 1.19;
    }
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(1.0, 0.0, 0.0, 0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vec3 n = unfold(texelFetch(uFaces, at, 0).zw), off = place.xyz - uEye;
    float far = length(off), clear = 0.012 + 0.0022 * far;
    vec3 dir = off / far, p = place.xyz + n * (dot(n, SUN) < 0.0 ? -clear : clear);
    float open_ = textureLod(uRoof, vec3(roofed(p, uSecs), 0.0), 0.0).r, sun = 0.0;
    vec2 q = as_sun(p), wide = vec2(length(vec3(uFromSun[0].x, uFromSun[1].x, uFromSun[2].x)), length(vec3(uFromSun[0].y, uFromSun[1].y, uFromSun[2].y))) * 0.5;
    if (open_ > 0.01) {
        for (int i = 0; i < uMany; i++) {
            vec2 u = pick(1.0 + float(i));
            float gap = clamp(textureLod(uShade, q + (u - 0.5) * 0.012, 0.0).r - p.z, 0.05, 6.0), r = 0.004 + gap * 0.013 * sqrt(u.x), a = 6.2831853 * u.y;
            sun += textureLod(uShade, q + r * vec2(cos(a), sin(a)) * wide, 0.0).r > p.z + 0.025 + 0.003 * far ? 0.0 : 1.0;
        }
    }
    vec3 side = normalize(abs(n.z) < 0.9 ? cross(vec3(0.0, 0.0, 1.0), n) : cross(vec3(1.0, 0.0, 0.0), n)), other = cross(n, side);
    vec3 light = vec3(0.0);
    float open = 0.0;
    for (int i = 0; i < uMany; i++) {
        vec2 u = pick(6.0 + float(i));
        float r = sqrt(u.x), a = 6.2831853 * u.y;
        vec3 way = side * r * cos(a) + other * r * sin(a) + n * sqrt(1.0 - u.x);
        float reach = 0.03 + 0.75 * pow(fract(u.x * 7.3 + u.y * 3.1), 1.6), free_ = 1.0;
        vec3 there = place.xyz + n * clear + way * reach, tint = vec3(0.0);
        vec2 to;
        if (shown(there, to)) {
            vec4 is = textureLod(uPlace, to, 0.0);
            float gap = length(there - uEye) - length(is.xyz - uEye);
            if (is.w > 0.5 && gap > 0.008 && gap < 0.9) {
                free_ = 0.0;
                // What it is lit with is what the picture before had there.
                tint = min(textureLod(uWas, to, 0.0).rgb, vec3(2.0)) * (1.0 - uFresh);
            }
        }
        // Down among the stalks little of what comes from above is left, and
        // under what hangs over it less.
        float over = textureLod(uShade, as_sun(there), 0.0).r > there.z + 0.10 ? 0.52 : 1.0;
        float deep = 0.42 + 0.58 * smoothstep(0.0, 2.8, there.z);
        light += mix(tint, beyond(way, uBright) * over * deep, free_);
        open += free_ * mix(1.0, over, 0.5);
    }
    vec3 mirrored = vec3(0.0);
    if (place.z < 0.0) {
        vec3 on = uEye - dir * (uEye.z / dir.z);
        vec3 way = reflect(dir, normalize(vec3(rippled(on.xy, uSecs, uRain, length(on - uEye)), 1.0)));
        way.z = max(way.z, 0.02);
        mirrored = min(mirrored_(on, normalize(way)), vec3(8.0));
    } else if (place.w > 1.25) {
        vec3 way = reflect(dir, n);
        // Mostly it is other leaves, the more so the deeper down it lies.
        float free_ = (0.10 + 0.45 * smoothstep(0.3, 4.0, place.z + 1.5 * way.z)) * (textureLod(uShade, as_sun(p + 0.8 * way), 1.0).r > p.z + 0.8 * way.z + 0.10 ? 0.45 : 1.0);
        mirrored = mix(vec3(0.030, 0.055, 0.018), beyond(way, uBright), free_);
    }
    oBase = vec4(sun / float(uMany) * open_, mirrored);
    oFaces = vec4(light, open) / float(uMany);
}
