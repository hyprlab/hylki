// Take out what grain is left: each point leans on those around it that lie
// on the same surface, the more the fewer pictures it has been there for.
in vec2 vUv;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uAge;
uniform vec3 uEye;
uniform int uStep;
ON(0) out vec4 oBase;
ON(1) out vec4 oFaces;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy), size = textureSize(uPlace, 0);
    vec4 place = texelFetch(uPlace, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    oBase = sun;
    oFaces = light;
    if (place.w < 0.5 || place.w > 2.9) return;
    float age = texelFetch(uAge, at, 0).r, far = length(place.xyz - uEye);
    vec3 n = unfold(texelFetch(uFaces, at, 0).zw);
    float reach = float(uStep), pixel = far * 0.0011;
    // Well settled places keep their fine shadows.
    float lets = mix(1.0, 0.16, smoothstep(6.0, 48.0, age)), sharp = mix(1.0, 0.05, smoothstep(3.0, 12.0, age));
    if (uStep > 2) sharp *= 0.35;
    // What something quick has just laid bare has one look at the light, which
    // may be far off: it takes what those around it have, bright or dark.
    float bare = 4.0 * smoothstep(5.0, 1.0, age);
    vec4 a = sun, b = light;
    float wa = 1.0, wb = 1.0, own = dot(light.rgb, vec3(0.3, 0.5, 0.2));
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        if (x == 0 && y == 0) continue;
        ivec2 q = at + ivec2(x, y) * uStep;
        if (any(lessThan(q, ivec2(0))) || any(greaterThanEqual(q, size))) continue;
        vec4 p = texelFetch(uPlace, q, 0);
        if (floor(p.w) != floor(place.w)) continue;
        vec3 d = p.xyz - place.xyz;
        float same = exp(-abs(dot(d, n)) / (pixel * reach * 0.9 + 0.002) - dot(d, d) / (pixel * pixel * reach * reach * 90.0));
        same *= pow(max(dot(n, unfold(texelFetch(uFaces, q, 0).zw)), 0.0), 8.0) * (x == 0 || y == 0 ? 0.7 : 0.5);
        vec4 s = texelFetch(uSunNow, q, 0), l = texelFetch(uLightNow, q, 0);
        float to = same * sharp, all = same * lets * exp(-abs(dot(l.rgb, vec3(0.3, 0.5, 0.2)) - own) / (0.6 * own + 0.04 + bare));
        a += s * to;
        wa += to;
        b += l * all;
        wb += all;
    }
    oBase = a / wa;
    oFaces = b / wb;
}
