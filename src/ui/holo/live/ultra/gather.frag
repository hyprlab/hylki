// Add this picture's few rays to those of the pictures before, for as long as
// they were for the same place.
in vec2 vUv;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uSunWas;
uniform highp sampler2D uLightWas;
uniform highp sampler2D uPlaceWas;
uniform highp sampler2D uAgeWas;
uniform float uFresh;    // 1 when there is nothing to go on with
uniform vec3 uEye;
ON(0) out vec4 oBase;    // the sun, and what is mirrored
ON(1) out vec4 oFaces;   // the light from all around
ON(2) out vec4 oGlow;    // how many pictures are in it

// What is no number would stay in the sum for good.
vec4 sound(vec4 c) {
    return any(isnan(c)) || any(isinf(c)) ? vec4(0.0) : c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy), size = textureSize(uPlace, 0);
    vec4 place = texelFetch(uPlace, at, 0), sun = sound(texelFetch(uSunNow, at, 0)), light = sound(texelFetch(uLightNow, at, 0));
    vec4 moves = texelFetch(uFaces, at, 0);
    bool lit = light.a >= 0.0, mirrors = sun.g >= 0.0;
    if (!lit) {
        // Its turn is in the next picture: until then those beside it do.
        light = vec4(0.0);
        float many = 0.0;
        for (int i = 0; i < 4; i++) {
            ivec2 q = clamp(at + ivec2(i < 2 ? 2 * i - 1 : 0, i < 2 ? 0 : 2 * i - 5), ivec2(0), size - 1);
            vec4 l = sound(texelFetch(uLightNow, q, 0));
            float w = l.a < 0.0 ? 0.0 : 0.01 + exp(-8.0 * length(texelFetch(uPlace, q, 0).xyz - place.xyz));
            light += max(l, 0.0) * w;
            many += w;
        }
        light /= max(many, 1e-3);
    }
    if (!mirrors) {
        sun.gba = vec3(0.0);
        float many = 0.0;
        for (int i = 0; i < 4; i++) {
            vec4 l = sound(texelFetch(uSunNow, clamp(at + ivec2(i < 2 ? 2 * i - 1 : 0, i < 2 ? 0 : 2 * i - 5), ivec2(0), size - 1), 0));
            if (l.g < 0.0) continue;
            sun.gba += l.gba;
            many += 1.0;
        }
        sun.gba /= max(many, 1.0);
    }
    oBase = sun;
    oFaces = light;
    oGlow = vec4(1.0, 0.0, 0.0, 1.0);
    if (place.w < 0.5 || place.w > 2.9 || uFresh > 0.5) return;
    ivec2 was = ivec2(gl_FragCoord.xy - moves.xy * vec2(size));
    if (any(lessThan(was, ivec2(0))) || any(greaterThanEqual(was, size))) return;
    vec3 n = vec3(moves.zw, 1.0 - abs(moves.z) - abs(moves.w));
    if (n.z < 0.0) n.xy = (1.0 - abs(n.yx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.y < 0.0 ? -1.0 : 1.0);
    n = normalize(n);
    float far = length(place.xyz - uEye), wide = 0.004 + 0.0040 * far;
    // The nearest to it of those about there.
    float best = 1e9;
    ivec2 from = was;
    for (int i = 0; i < 9; i++) {
        ivec2 q = clamp(was + ivec2(i % 3, i / 3) - 1, ivec2(0), size - 1);
        vec4 p = texelFetch(uPlaceWas, q, 0);
        vec3 d = p.xyz - place.xyz;
        float off = 4.0 * abs(dot(d, n)) + length(d) + (i == 4 ? 0.0 : 0.35 * wide) + (floor(p.w) == floor(place.w) ? 0.0 : 1e3);
        if (off < best) {
            best = off;
            from = q;
        }
    }
    bool swims = place.w >= 2.0;
    if (best > wide * (swims ? 6.0 : 2.5)) return;
    float age = min(texelFetch(uAgeWas, from, 0).r + 1.0, 96.0);
    vec4 a = sound(texelFetch(uSunWas, from, 0)), b = sound(texelFetch(uLightWas, from, 0));
    // Shadows of what swims go by quickly, the light all around does not.
    float quick = 1.0 / min(age, swims ? 6.0 : 14.0), slow = (lit ? 1.0 : 0.25) / min(age, swims ? 16.0 : 80.0);
    // Spots of light that nothing around bears out are let in little by
    // little.
    float most = 3.0 * dot(b.rgb, vec3(0.3, 0.5, 0.2)) + 0.25, is = dot(light.rgb, vec3(0.3, 0.5, 0.2));
    if (age > 4.0 && is > most) light.rgb *= most / is;
    oBase = vec4(mix(a.r, sun.r, quick), mix(a.gba, sun.gba, (mirrors ? 1.0 : 0.25) / min(age, 5.0)));
    oFaces = mix(b, light, slow);
    oGlow = vec4(age, 0.0, 0.0, 1.0);
}
