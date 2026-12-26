// The same as rays.comp finds, for cards that do not trace rays: the sun by a
// picture taken from it, and the light all around by what the picture itself
// shows to be in its way.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uFaces;
uniform highp sampler2D uBase;
uniform highp sampler2D uShade;
uniform highp sampler2D uShadeToo;
uniform highp sampler3D uBlock;
uniform mat4 uFromSun;
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec2 uSize;
uniform float uTurn;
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

float above(vec2 q) {
    return max(textureLod(uShade, q, 0.0).r, textureLod(uShadeToo, q, 0.0).r);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    oBase = vec4(1.0, 0.0, 0.0, 0.0);
    oFaces = vec4(0.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5) return;
    vec3 n = unfold(texelFetch(uFaces, at, 0).zw), off = place.xyz - uEye, dir = normalize(off);
    if (place.w > 2.9) {
        vec3 way = reflect(dir, n);
        way.z = -abs(way.z);
        way = normalize(way);
        // The bottom it would meet: pale sand along the lane, and the reef on
        // both sides of that, higher the farther from it.
        vec3 c = open_water(way, uEye.z);
        float down = max(-way.z, 0.02), t = 9.6 / down;
        vec2 there = place.xy + way.xy * t;
        float off_ = abs(there.x - 0.8 * sin(there.y * 0.27 + 0.6)), wall = smoothstep(1.5 + 0.10 * there.y, 5.0 + 0.16 * there.y, off_);
        t *= 1.0 - 0.45 * wall;
        there = place.xy + way.xy * t;
        if (t < 40.0 && there.y > 0.0) {
            vec4 lie = textureLod(uBlock, vec3(there * 0.35, 0.3), 0.0), spots = textureLod(uBlock, vec3(there * 1.3, 0.7), 0.0);
            vec3 reef = mix(vec3(0.03, 0.05, 0.04), vec3(0.16, 0.13, 0.11), smoothstep(0.35, 0.65, spots.g)) * mix(vec3(1.0), vec3(1.3, 0.7, 1.2), smoothstep(0.4, 0.6, lie.b));
            vec3 bottom = mix(vec3(0.62, 0.56, 0.44) * (0.7 + 0.6 * lie.g), reef, smoothstep(0.10, 0.50, wall + 1.1 * (spots.b - 0.45) + 0.7 * (lie.b - 0.45)));
            float z = -9.6 + 4.3 * wall;
            c = through_water(bottom * (sunlight(z) * 0.24 + open_water(vec3(0.0, 0.0, 1.0), z) * 0.5), way, t, uEye.z);
        }
        oBase = vec4(1.0, c);
        return;
    }
    float far = length(off), clear = 0.02 + 0.003 * far;
    vec3 p = place.xyz + n * (dot(n, SUN) < 0.0 ? -clear : clear);
    vec2 q = (uFromSun * vec4(p, 1.0)).xy * 0.5 + 0.5;
    float sun = 0.0;
    for (int i = 0; i < uMany; i++) {
        vec2 u = pick(1.0 + float(i));
        // As wide as the shadow of what stands over it there is soft.
        float gap = clamp(above(q + (u - 0.5) * 0.02) - p.z, 0.05, 6.0), r = gap * 0.035 * sqrt(u.x), a = TAU * u.y;
        float up = above(q + r * vec2(cos(a), sin(a)) * vec2(length(vec3(uFromSun[0].x, uFromSun[1].x, uFromSun[2].x)), length(vec3(uFromSun[0].y, uFromSun[1].y, uFromSun[2].y))) * 0.5);
        sun += up > p.z + 0.03 + 0.004 * far ? 0.0 : 1.0;
    }
    // Which ways are open: a few at a time, over many pictures.
    vec3 side = normalize(abs(n.z) < 0.9 ? cross(vec3(0.0, 0.0, 1.0), n) : cross(vec3(1.0, 0.0, 0.0), n)), other = cross(n, side);
    vec3 light = vec3(0.0);
    float open = 0.0;
    for (int i = 0; i < uMany; i++) {
        vec2 u = pick(6.0 + float(i));
        float r = sqrt(u.x), a = TAU * u.y;
        vec3 way = side * r * cos(a) + other * r * sin(a) + n * sqrt(1.0 - u.x);
        float reach = 0.05 + 0.75 * fract(u.x * 7.3 + u.y * 3.1), free_ = 1.0;
        vec3 there = place.xyz + n * clear + way * reach, tint = vec3(0.0);
        vec4 c = uSee * vec4(there, 1.0);
        vec2 to = c.xy / c.w * 0.5 + 0.5;
        if (c.w > 0.0 && all(greaterThan(to, vec2(0.0))) && all(lessThan(to, vec2(1.0)))) {
            vec4 is = textureLod(uPlace, to, 0.0);
            float gap = length(there - uEye) - length(is.xyz - uEye);
            if (is.w > 0.5 && is.w < 2.9 && gap > 0.01 && gap < 1.2) {
                free_ = 0.0;
                tint = textureLod(uBase, to, 0.0).rgb;
            }
        }
        // And under what hangs over it all the way up.
        float over = above((uFromSun * vec4(there, 1.0)).xy * 0.5 + 0.5) > there.z + 0.10 ? 0.45 : 1.0;
        light += open_water(way, place.z) * mix(tint * 0.55, vec3(1.0), free_) * over;
        open += free_ * over;
    }
    vec3 mirrored = place.w >= 2.0 ? open_water(reflect(dir, n), place.z) * 0.8 : vec3(0.0);
    oBase = vec4(sun / float(uMany), mirrored);
    oFaces = vec4(light, open) / float(uMany);
}
