// The light, now that it is known what gets to each point: the sun on leaves
// and through them, what comes from all around, the water on everything, the
// brook over its bed, and the mist between.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform vec3 uEye;
uniform vec3 uUp;
uniform vec2 uSize;
uniform float uSecs;
uniform float uBright;
uniform float uRain;
out vec4 oColor;

const float PI = 3.14159265;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

// Light the brook's skin gathers on its bed.
float net(vec2 p) {
    vec2 q = p * 5.5 + 0.35 * vec2(sin(1.3 * uSecs + 3.0 * p.y), cos(1.1 * uSecs + 4.0 * p.x));
    vec3 a = swell(q + vec2(0.4, 0.9) * uSecs * 0.5), b = swell(q * 1.4 - vec2(0.5, -0.7) * uSecs * 0.6 + 9.0);
    return 0.35 + 2.6 * pow(1.0 - min(abs(a.x + b.x) * 2.2, 1.0), 4.0);
}

vec3 lit(ivec2 at, bool drowned) {
    vec4 place = texelFetch(uPlace, at, 0), base = texelFetch(uBase, at, 0), faces = texelFetch(uFaces, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 n = unfold(faces.xy), dir = normalize(place.xyz - uEye);
    float gloss = drowned ? 0.0 : faces.z, through = base.a;
    vec3 beam = sunlight(uBright) * sun.r;
    if (drowned) beam *= net(place.xy);
    float to = dot(n, SUN);
    vec3 thin = through_leaf(base.rgb) * through;
    // On the side it comes from, and through to the other.
    vec3 c = beam / PI * (base.rgb * max(to, 0.0) * (1.0 - 0.30 * through) + thin * max(-to, 0.0) * 0.92);
    // A little gets round every edge of what is thin or soft.
    c += beam / PI * thin * 0.10 * (1.0 - abs(to));
    vec3 pits = pow(vec3(max(faces.w, 0.0)), 1.0 / (1.0 + 2.2 * base.rgb));
    c += light.rgb * (base.rgb * pits + thin * 0.40);
    if (gloss > 0.0) {
        float rough = mix(0.60, 0.17, min(gloss, 1.0)), a = rough * rough, facing = clamp(-dot(n, dir), 0.02, 1.0);
        vec3 half_ = normalize(SUN - dir);
        float nh = max(dot(n, half_), 0.0), d = nh * nh * (a * a - 1.0) + 1.0, vh = max(dot(half_, -dir), 0.0);
        float k = a * 0.5, near = max(to, 0.0);
        float shine = a * a / (PI * d * d) * (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * 0.25 / ((near * (1.0 - k) + k) * (facing * (1.0 - k) + k));
        c += beam * near * min(shine, 2.6) * min(gloss, 1.0);
        float skim = 0.04 + 0.96 * pow(1.0 - facing, 5.0) * (1.0 - 0.75 * rough);
        c = mix(c, sun.gba, skim * min(gloss, 1.0) * (0.35 + 0.65 * faces.w));
    }
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    vec3 dir = normalize(vDir);
    if (place.w < 0.5) {
        oColor = vec4(mist(dir, uBright), 1.0);
        return;
    }
    vec3 off = place.xyz - uEye;
    float far = length(off);
    dir = off / far;
    if (place.z >= 0.0) {
        oColor = vec4(through_air(lit(at, false), dir, far, place.z, uBright), 1.0);
        return;
    }
    // The bed, seen through the brook's skin: bent aside by it, and browner
    // the longer the way through the water is.
    float near = -uEye.z / dir.z;
    vec3 on = uEye + dir * near;
    vec2 lean = rippled(on.xy, uSecs, uRain, near);
    vec3 up = normalize(vec3(lean, 1.0));
    float deep = min(far - near, 1.2);
    ivec2 bent = clamp(at - ivec2(lean * vec2(1.0, 0.35) * deep * 0.55 * uSize.y / (2.0 * length(uUp) * near)), ivec2(0), ivec2(uSize) - 1);
    vec4 bed = texelFetch(uPlace, bent, 0);
    if (bed.z >= 0.0 || bed.w < 0.5) {
        bent = at;
        bed = place;
    }
    vec3 c = lit(bent, true);
    float way = min(max(length(bed.xyz - uEye) - near, 0.0), 2.0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 left = exp(-way * vec3(0.95, 1.05, 1.90));
    c = c * left + (vec3(0.022, 0.028, 0.012) * light.rgb + vec3(0.006, 0.007, 0.003) * sunlight(uBright) * sun.r) * (1.0 - left);
    float facing = clamp(-dot(up, dir), 0.0, 1.0), back = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    c = mix(c, sun.gba, back);
    // The sun in it, broken up.
    vec3 mirrored = reflect(dir, up);
    c += sunlight(uBright) * sun.r * back * min(pow(max(dot(mirrored, SUN), 0.0), 420.0) * 60.0, 40.0);
    // Where it runs out on the bank there is a bright line of it.
    float rim = smoothstep(0.030, 0.0, way) * 0.5;
    c = mix(c, light.rgb * 0.35, rim * 0.35);
    oColor = vec4(through_air(c, dir, near, 0.0, uBright), 1.0);
}
