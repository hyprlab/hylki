// The edges: each picture is taken from a little beside the last, and all of
// them together are one that is finer than any.
in vec2 vUv;
uniform highp sampler2D uNow;
uniform highp sampler2D uWas;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform float uFresh;
out vec4 oColor;

// One point that is no number would be spread by the glow, and flash up as a
// black patch.
vec3 sound(vec3 c) {
    return any(isnan(c)) || any(isinf(c)) ? vec3(0.0) : c;
}

vec3 squeezed(vec3 c) {
    c = sound(c);
    return c / (1.0 + max(c.r, max(c.g, c.b)));
}

vec3 loosened(vec3 c) {
    return c / max(1.0 - max(c.r, max(c.g, c.b)), 1e-3);
}

// The picture before, read a little sharper than in between.
vec3 before(vec2 uv, vec2 size) {
    vec2 p = uv * size, mid = floor(p - 0.5) + 0.5, f = p - mid;
    vec2 a = f * (-0.5 + f * (1.0 - 0.5 * f)), b = 1.0 + f * f * (-2.5 + 1.5 * f), c = f * (0.5 + f * (2.0 - 1.5 * f)), d = f * f * (-0.5 + 0.5 * f);
    vec2 w = b + c, to = c / w;
    vec2 p0 = (mid - 1.0) / size, p1 = (mid + to) / size, p3 = (mid + 2.0) / size;
    vec4 sum = vec4(textureLod(uWas, vec2(p1.x, p0.y), 0.0).rgb, 1.0) * w.x * a.y;
    sum += vec4(textureLod(uWas, vec2(p0.x, p1.y), 0.0).rgb, 1.0) * a.x * w.y;
    sum += vec4(textureLod(uWas, p1, 0.0).rgb, 1.0) * w.x * w.y;
    sum += vec4(textureLod(uWas, vec2(p3.x, p1.y), 0.0).rgb, 1.0) * d.x * w.y;
    sum += vec4(textureLod(uWas, vec2(p1.x, p3.y), 0.0).rgb, 1.0) * w.x * d.y;
    return max(sound(sum.rgb / sum.a), 0.0);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy), size = textureSize(uNow, 0);
    vec3 now = squeezed(texelFetch(uNow, at, 0).rgb), sum = vec3(0.0), squares = vec3(0.0);
    vec2 moves = vec2(0.0);
    float near = 1e9, flies = 0.0;
    for (int i = 0; i < 9; i++) {
        ivec2 q = clamp(at + ivec2(i % 3, i / 3) - 1, ivec2(0), size - 1);
        vec3 c = squeezed(texelFetch(uNow, q, 0).rgb);
        sum += c;
        squares += c * c;
        // An edge goes along with what is in front of it.
        vec4 g = texelFetch(uFaces, q, 0), p = texelFetch(uPlace, q, 0);
        float far = p.w < 0.5 || p.w > 2.9 ? 1e8 : dot(g.xy, g.xy) > 0.0 ? 1.0 : 2.0;
        if (far < near) {
            near = far;
            moves = g.xy;
            flies = p.w > 2.4 && p.w < 2.9 ? 1.0 : 0.0;
        }
    }
    vec2 uv = vUv - moves;
    if (uFresh > 0.5 || any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
        oColor = vec4(loosened(now), 1.0);
        return;
    }
    vec3 mean = sum / 9.0, wide = sqrt(max(squares / 9.0 - mean * mean, 0.0)) * 1.35 + 0.002;
    vec3 was = clamp(squeezed(before(uv, vec2(size))), mean - wide, mean + wide);
    // Wings that beat this fast would smear.
    float quick = max(0.075 + 0.10 * min(length(moves * vec2(size)), 1.0), QUICK * flies);
    oColor = vec4(loosened(mix(was, now, quick)), 1.0);
}
