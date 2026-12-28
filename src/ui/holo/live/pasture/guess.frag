// The same as rays.comp finds, for cards that do not trace rays: the sun by
// two pictures taken from it, the light all around by what the picture itself
// shows to be in its way.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uFaces;
uniform highp sampler2D uCoats;
uniform highp sampler2D uShade;
uniform highp sampler2D uShadeFar;
uniform highp sampler2D uWas;
uniform mat4 uFromSun;
uniform mat4 uFromSunFar;
uniform mat4 uSee;
uniform vec3 uEye;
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

vec2 as_sun(mat4 m, vec3 p) {
    return (m * vec4(p, 1.0)).xy * 0.5 + 0.5;
}

float free_(highp sampler2D shade, mat4 m, vec3 p, int looks, float far) {
    vec2 q = as_sun(m, p), wide = vec2(length(vec3(m[0].x, m[1].x, m[2].x)), length(vec3(m[0].y, m[1].y, m[2].y))) * 0.5;
    float own = dot(p, SUN), sum = 0.0;
    for (int i = 0; i < looks; i++) {
        vec2 u = pick(1.0 + float(i));
        float gap = clamp(textureLod(shade, q + (u - 0.5) * 0.004, 0.0).r - own, 0.02, 25.0), r = 0.0015 + 0.00008 * far + gap * 0.0055 * sqrt(u.x), a = 6.2831853 * u.y;
        sum += textureLod(shade, q + r * vec2(cos(a), sin(a)) * wide, 0.0).r > own + 0.012 + 0.0016 * far ? 0.0 : 1.0;
    }
    return sum / float(looks);
}

bool within(vec2 at) {
    return all(greaterThan(at, vec2(0.01))) && all(lessThan(at, vec2(0.99)));
}

// Where a place is in the picture, and whether.
bool shown(vec3 p, out vec2 at) {
    vec4 c = uSee * vec4(p, 1.0);
    at = c.xy / c.w * 0.5 + 0.5;
    return c.w > 0.1 && all(greaterThan(at, vec2(0.0))) && all(lessThan(at, vec2(1.0)));
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(1.0, 0.0, 0.0, 0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vec3 n = unfold(texelFetch(uFaces, at, 0).zw), off = place.xyz - uEye;
    float far = length(off), clear = 0.0030 + 0.0010 * far;
    vec3 dir = off / far, p = place.xyz + n * (dot(n, SUN) < 0.0 ? -clear : clear);
    if (far < 130.0) {
        if (within(as_sun(uFromSun, p))) oBase.r = free_(uShade, uFromSun, p, uMany, far);
        else if (within(as_sun(uFromSunFar, p))) oBase.r = free_(uShadeFar, uFromSunFar, p, uMany, far);
    }
    vec3 side = normalize(abs(n.z) < 0.9 ? cross(vec3(0.0, 0.0, 1.0), n) : cross(vec3(1.0, 0.0, 0.0), n)), other = cross(n, side);
    // Down among the blades most of what one sees all around is other blades.
    float open_ = texelFetch(uCoats, at, 0).w;
    vec3 light = vec3(0.0);
    int looks = far > 60.0 ? 1 : uMany;
    for (int i = 0; i < looks; i++) {
        vec2 u = pick(6.0 + float(i));
        float r = sqrt(u.x), a = 6.2831853 * u.y;
        vec3 way = side * r * cos(a) + other * r * sin(a) + n * sqrt(1.0 - u.x);
        float reach = 0.010 + 0.24 * pow(fract(u.x * 7.3 + u.y * 3.1), 1.7), some = 1.0;
        vec3 there = place.xyz + n * clear + way * reach, tint = vec3(0.0);
        vec2 to;
        if (far < 40.0 && shown(there, to)) {
            vec4 is = textureLod(uPlace, to, 0.0);
            float gap = length(there - uEye) - length(is.xyz - uEye);
            if (is.w > 0.5 && gap > 0.004 && gap < 0.30) {
                some = 0.0;
                // What it is lit with is what the picture before had there.
                tint = min(textureLod(uWas, to, 0.0).rgb, vec3(2.0)) * (1.0 - uFresh);
            }
        }
        vec3 around_ = vec3(0.115, 0.170, 0.036), above = way.z > 0.0 ? mix(around_, lofty(way), smoothstep(0.0, 0.35, way.z)) : around_ * 0.6;
        light += mix(tint, mix(around_ * 0.32, above, open_), some);
    }
    vec3 mirrored = vec3(0.0);
    if (place.w > 1.25) {
        vec3 way = reflect(dir, n);
        mirrored = mix(vec3(0.050, 0.080, 0.020), dome(normalize(vec3(way.xy, abs(way.z)))), 0.25 + 0.65 * smoothstep(-0.1, 0.5, way.z));
    }
    oBase.gba = mirrored;
    oFaces = vec4(light / float(looks), 1.0);
}
