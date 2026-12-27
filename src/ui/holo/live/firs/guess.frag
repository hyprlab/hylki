// The same as rays.comp finds, for cards that do not trace rays: the sun by
// pictures taken from it, the light all around by what the picture itself
// shows to be in its way, and the creek by the picture before.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uFaces;
uniform highp sampler2D uWas;
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec2 uSize;
uniform float uSecs;
uniform float uTurn;
uniform float uBright;
uniform float uFresh;
uniform int uMany;       // how often it looks, each picture
uniform vec4 uBirds[10];  // the middle of each, and how large it is
ON(0) out vec4 oBase;
ON(1) out vec4 oFaces;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

// With no order between one point and the next, as in rays.comp: on snow it
// would show as a weave.
vec2 deal(int which) {
    uvec2 q = (uvec2(gl_FragCoord.xy) + uint(101 * which)) * uvec2(1597334673u, 3812015801u);
    uint n = (q.x ^ q.y) * 1597334673u;
    n = (n ^ (n >> 16u)) * 2246822519u;
    uint m = (n ^ (n >> 13u)) * 3266489917u;
    return fract(vec2(n >> 8u, m >> 8u) / 16777216.0 + (mod(uTurn, 1024.0) + 17.0 * float(which)) * vec2(0.7548776662, 0.5698402910));
}

// How much of the sun is free from there, looked for a few times.
float free_(highp sampler2D shade, mat4 from, vec3 p, float least, float bias) {
    float own = dot(p, SUN), sum = 0.0;
    vec2 q = as_sun(from, p), wide = 0.5 * vec2(length(vec3(from[0].x, from[1].x, from[2].x)), length(vec3(from[0].y, from[1].y, from[2].y)));
    for (int i = 0; i < uMany; i++) {
        vec2 u = deal(1 + i);
        float gap = clamp(textureLod(shade, q + (u - 0.5) * 0.006, 0.0).r - own, 0.05, 30.0), r = least + gap * 0.0080 * sqrt(u.x), a = 6.2831853 * u.y;
        sum += textureLod(shade, q + r * vec2(cos(a), sin(a)) * wide, 0.0).r > own + bias ? 0.0 : 1.0;
    }
    return sum / float(uMany);
}

// Where a place is in the picture, and whether.
bool shown(vec3 p, out vec2 at) {
    vec4 c = uSee * vec4(p, 1.0);
    at = c.xy / c.w * 0.5 + 0.5;
    return c.w > 0.1 && all(greaterThan(at, vec2(0.0))) && all(lessThan(at, vec2(1.0)));
}

// What the creek mirrors, as far as the picture has it.
vec3 mirrored_(vec3 from, vec3 way) {
    vec3 c = beyond(way, uBright) * 0.60;
    float t = 0.06, step_ = 0.12, shift = deal(4).x;
    for (int i = 0; i < 26; i++) {
        vec3 p = from + way * (t + step_ * shift);
        vec2 at;
        if (!shown(p, at)) break;
        vec4 is = textureLod(uPlace, at, 0.0);
        float gap = length(p - uEye) - length(is.xyz - uEye);
        if (is.w > 0.5 && gap > 0.0 && gap < step_ * 1.8 + 0.10) {
            float edge = smoothstep(0.0, 0.06, min(min(at.x, 1.0 - at.x), 1.0 - at.y));
            return mix(c, textureLod(uWas, at, 0.0).rgb, edge * (1.0 - uFresh));
        }
        t += step_;
        step_ *= 1.21;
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
    bool bird = place.w >= 2.0, snow = abs(place.w - 1.1) < 0.04, drowned = place.z < 0.0 && !bird;
    float far = length(off), clear = 0.012 + 0.0018 * far;
    vec3 dir = off / far, p = place.xyz + n * (dot(n, SUN) < 0.0 && !snow ? -clear : clear);
    float sun = 0.5, least = snow ? 0.040 : 0.006;
    // So low a sun would draw every face and every point of its pictures on
    // the snow.
    if (snow) p += n * 0.020;
    if (within(as_sun(uFromSun, p))) sun = free_(uShade, uFromSun, p, least, 0.05 + 0.003 * far);
    else if (within(as_sun(uFromSunFar, p))) sun = free_(uShadeFar, uFromSunFar, p, least, 0.14 + 0.004 * far);
    // An animal's own body is in the way of what faces away from the sun.
    if (bird) sun *= smoothstep(-0.25, 0.15, dot(n, SUN)) * 0.9 + 0.1;
    // The animals are not in the sun's pictures: each is a ball in its way.
    float shut = 1.0;
    for (int i = 0; i < 10; i++) {
        vec4 b = uBirds[i];
        vec3 to = b.xyz - place.xyz;
        float d = dot(to, SUN), r = 0.42 * b.w, l = length(to);
        if (b.w <= 0.0 || bird && l < b.w * 1.6) continue;
        if (d > 0.0) sun *= smoothstep(0.80, 1.15, length(to - SUN * d) / (r + 0.004 * d));
        shut *= 1.0 - 0.75 * clamp(dot(n, to / l), 0.0, 1.0) * min(r * r / (l * l), 1.0);
    }
    vec3 side = normalize(abs(n.z) < 0.9 ? cross(vec3(0.0, 0.0, 1.0), n) : cross(vec3(1.0, 0.0, 0.0), n)), other = cross(n, side);
    vec3 light = vec3(0.0);
    float open = 0.0;
    for (int i = 0; i < uMany; i++) {
        vec2 u = deal(6 + i);
        float r = sqrt(u.x), a = 6.2831853 * u.y;
        vec3 way = side * r * cos(a) + other * r * sin(a) + n * sqrt(1.0 - u.x);
        float reach = 0.04 + 1.10 * pow(fract(u.x * 7.3 + u.y * 3.1), 1.6), free_ = 1.0;
        vec3 there = place.xyz + n * clear + way * reach, tint = vec3(0.0);
        vec2 to;
        if (shown(there, to)) {
            vec4 is = textureLod(uPlace, to, 0.0);
            float gap = length(there - uEye) - length(is.xyz - uEye);
            if (is.w > 0.5 && gap > 0.010 && gap < 1.2) {
                free_ = 0.0;
                // What it is lit with is what the picture before had there.
                tint = min(textureLod(uWas, to, 0.0).rgb, vec3(2.0)) * (1.0 - uFresh);
            }
        }
        // Farther off there are trees all around, and only above it is open.
        float deep = 0.62 + 0.38 * smoothstep(0.0, 0.9, way.z);
        light += mix(tint, beyond(way, uBright) * deep, free_);
        open += free_;
    }
    light *= shut;
    vec3 mirrored = vec3(0.0);
    if (drowned) {
        vec3 on = uEye - dir * (uEye.z / dir.z);
        vec3 way = reflect(dir, normalize(vec3(rippled(on.xy, uSecs, length(on - uEye)), 1.0)));
        way.z = max(way.z, 0.02);
        mirrored = min(mirrored_(on, normalize(way)), vec3(8.0));
    } else if (fract(place.w) > 0.25) {
        mirrored = beyond(reflect(dir, n), uBright) * 0.75;
    }
    oBase = vec4(sun, mirrored);
    oFaces = vec4(light, open) / float(uMany);
}
