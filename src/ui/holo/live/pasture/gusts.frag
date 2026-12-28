// The gusts over the field, now and at the picture before: broad ones that
// run on, and what flutters in them.
in vec2 vUv;
uniform highp sampler3D uBlock;
uniform float uSecs;
uniform float uBefore;
out vec4 oColor;

vec2 gust(vec2 at, float secs) {
    vec2 on = at - vec2(5.4, 1.9) * secs / GUSTED;
    float broad = textureLod(uBlock, vec3(on, 0.11 + 0.0021 * secs), 0.0).b, mid = textureLod(uBlock, vec3(on * 3.0 - vec2(1.1, 0.7) * secs / GUSTED, 0.63), 0.0).a;
    float all = smoothstep(0.30, 0.88, 0.62 * broad + 0.38 * mid);
    return vec2(all, textureLod(uBlock, vec3(on * 9.0, 0.27 + 0.02 * secs), 0.0).b * all);
}

void main() {
    vec2 is = gust(vUv, uSecs), was = gust(vUv, uBefore);
    oColor = vec4(is.x, was.x, is.y, was.y);
}
