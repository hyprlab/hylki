// As pasture/gusts.frag has them.
vec2 gust(vec2 p) {
    vec2 on = p / GUSTED - vec2(5.4, 1.9) * uSecs / GUSTED;
    float broad = textureLod(uBlock, vec3(on, 0.11 + 0.0021 * uSecs), 0.0).b, mid = textureLod(uBlock, vec3(on * 3.0 - vec2(1.1, 0.7) * uSecs / GUSTED, 0.63), 0.0).a;
    float all = smoothstep(0.30, 0.88, 0.62 * broad + 0.38 * mid);
    return vec2(all, 0.5 * all);
}
