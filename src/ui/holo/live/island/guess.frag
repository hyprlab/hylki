// The same as rays.comp finds, for cards that do not trace rays: the sun by a
// picture taken from it, the light all around by what the picture itself shows
// to be in its way, and what is mirrored by the picture before.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uFaces;
uniform highp sampler2D uShade;
uniform highp sampler2D uShadeFar;
uniform highp sampler2D uWas;
uniform mat4 uFromSun;
uniform mat4 uFromSunFar;
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec2 uSize;
uniform float uTurn;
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

// Where a place is in what the sun sees.
vec2 as_sun(mat4 from, vec3 p) {
    return (from * vec4(p, 1.0)).xy * 0.5 + 0.5;
}

bool within(vec2 q) {
    return all(lessThan(abs(q - 0.5), vec2(0.495)));
}

// How much of the sun is free from there, looked for a few times.
float free_(highp sampler2D shade, mat4 from, vec3 p, int looks, float far) {
    float own = dot(p, SUN), sum = 0.0;
    vec2 q = as_sun(from, p), wide = 0.5 * vec2(length(vec3(from[0].x, from[1].x, from[2].x)), length(vec3(from[0].y, from[1].y, from[2].y)));
    for (int i = 0; i < looks; i++) {
        vec2 u = pick(1.0 + float(i));
        float gap = clamp(textureLod(shade, q + (u - 0.5) * 0.006, 0.0).r - own, 0.05, 25.0), r = 0.006 + gap * 0.0055 * sqrt(u.x), a = 6.2831853 * u.y;
        sum += textureLod(shade, q + r * vec2(cos(a), sin(a)) * wide, 0.0).r > own + 0.10 + 0.004 * far ? 0.0 : 1.0;
    }
    return sum / float(looks);
}

// Where a place is in the picture, and whether.
bool shown(vec3 p, out vec2 at) {
    vec4 c = uSee * vec4(p, 1.0);
    at = c.xy / c.w * 0.5 + 0.5;
    return c.w > 0.1 && all(greaterThan(at, vec2(0.0))) && all(lessThan(at, vec2(1.0)));
}

// What stands over the water that way, as far as the picture has it, and
// whether anything does.
vec4 mirrored_(vec3 from, vec3 way, float far) {
    float t = 0.10 + 0.004 * far, step_ = 0.16 + 0.02 * far, shift = pick(4.0).x;
    for (int i = 0; i < 24; i++) {
        vec3 p = from + way * (t + step_ * shift);
        vec2 at;
        if (!shown(p, at)) return vec4(0.0);
        vec4 is = textureLod(uPlace, at, 0.0);
        float gap = length(p - uEye) - length(is.xyz - uEye);
        if (is.w > 0.5 && is.w < 2.9 && gap > step_ * 2.2 + 0.10 && far > 40.0) {
            // A trunk before it: what is seen beside that will do.
            at.x += i % 2 < 1 ? 0.0085 : -0.0085;
            is = textureLod(uPlace, at, 0.0);
            gap = length(p - uEye) - length(is.xyz - uEye);
        }
        if (is.w > 0.5 && is.w < 2.9 && gap > 0.0 && gap < step_ * 2.2 + 0.10) {
            float edge = smoothstep(0.0, 0.05, min(min(at.x, 1.0 - at.x), 1.0 - at.y));
            return vec4(min(textureLod(uWas, at, 0.0).rgb, vec3(6.0)), edge * (1.0 - uFresh));
        }
        t += step_;
        step_ *= 1.32;
    }
    return vec4(0.0);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(1.0, 0.0, 0.0, 0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vec3 n = unfold(texelFetch(uFaces, at, 0).zw), off = place.xyz - uEye;
    float far = length(off), clear = 0.010 + 0.0016 * far;
    vec3 dir = off / far, p = place.xyz + n * (dot(n, SUN) < 0.0 ? -clear : clear);
    bool water = place.w > 2.95;
    if (water) p = place.xyz + vec3(0.0, 0.0, 0.05);
    float sun = 1.0;
    int often = water ? 1 : uMany;
    if (far < 400.0) {
        if (within(as_sun(uFromSun, p))) sun = free_(uShade, uFromSun, p, often, far);
        else if (within(as_sun(uFromSunFar, p))) sun = free_(uShadeFar, uFromSunFar, p, often, far);
    }
    if (water) {
        vec3 way = reflect(dir, n);
        way.z = max(way.z, 0.012);
        // As in rays.comp, but fewer of them.
        float rough = 0.045 * smoothstep(30.0, 220.0, far);
        int ways = far > 30.0 ? 2 : 1;
        vec4 sum = vec4(0.0);
        for (int i = 0; i < ways; i++) {
            vec2 u = (pick(3.0 + float(i)) + vec2(0.0, float(i))) / vec2(1.0, float(ways)) - 0.5;
            vec3 to = way + vec3(rough * u.x, 0.4 * rough * u.x, rough * 1.6 * (u.y + 0.35));
            vec4 c = mirrored_(place.xyz, normalize(vec3(to.xy, max(to.z, 0.006))), far);
            sum += vec4(c.rgb * c.a, c.a);
        }
        oBase = vec4(sun, sum.rgb / max(sum.a, 0.001));
        oFaces = vec4(0.0, 0.0, 0.0, sum.a / float(ways));
        return;
    }
    vec3 side = normalize(abs(n.z) < 0.9 ? cross(vec3(0.0, 0.0, 1.0), n) : cross(vec3(1.0, 0.0, 0.0), n)), other = cross(n, side);
    vec3 light = vec3(0.0);
    float open = 0.0;
    int looks = far > 400.0 ? 1 : uMany;
    for (int i = 0; i < looks; i++) {
        vec2 u = pick(6.0 + float(i));
        float r = sqrt(u.x), a = 6.2831853 * u.y;
        vec3 way = side * r * cos(a) + other * r * sin(a) + n * sqrt(1.0 - u.x);
        float reach = 0.05 + 1.60 * pow(fract(u.x * 7.3 + u.y * 3.1), 1.6), free_ = 1.0;
        vec3 there = place.xyz + n * clear + way * reach, tint = vec3(0.0);
        vec2 to;
        if (far < 400.0 && shown(there, to)) {
            vec4 is = textureLod(uPlace, to, 0.0);
            float gap = length(there - uEye) - length(is.xyz - uEye);
            if (is.w > 0.5 && gap > 0.012 && gap < 1.9) {
                free_ = 0.0;
                // What it is lit with is what the picture before had there.
                tint = min(textureLod(uWas, to, 0.0).rgb, vec3(2.0)) * (1.0 - uFresh);
            }
        }
        vec3 from = way.z > 0.0 ? dome(way) : mix(vec3(0.33, 0.27, 0.26), vec3(0.20, 0.26, 0.28), smoothstep(-6.0, 4.0, place.x));
        light += mix(tint, from, free_);
        open += free_;
    }
    light /= float(looks);
    open /= float(looks);
    vec3 mirrored = vec3(0.0);
    if (place.w >= 2.0) {
        vec3 way = reflect(dir, n);
        way.z = max(way.z, 0.012);
        vec4 c = mirrored_(place.xyz + vec3(0.0, 0.0, 0.02), normalize(way), far);
        mirrored = c.rgb;
        open = c.a;
    } else if (place.w > 1.25) {
        vec3 way = reflect(dir, n);
        // Mostly it is other leaves.
        mirrored = mix(vec3(0.030, 0.050, 0.016), dome(normalize(vec3(way.xy, abs(way.z)))), 0.25 + 0.45 * smoothstep(-0.2, 0.6, way.z));
    }
    oBase = vec4(sun, mirrored);
    oFaces = vec4(light, open);
}
