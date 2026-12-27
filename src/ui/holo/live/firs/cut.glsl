// Twigs are cut out of the sheets of twigs.rs: how much of a point one
// covers. Far off, where the needles are finer than points, chance has to
// say, and the pictures that follow make an even shade of that.
uniform highp sampler2DArray uTwigs;
uniform float uTurn;

vec4 twig(vec4 tint, out float fine) {
    vec2 uv = vec2(tint.y * 0.5 + 0.5, tint.w);
    vec2 wide = fwidth(uv) * vec2(textureSize(uTwigs, 0).xy);
    fine = log2(max(max(wide.x, wide.y), 1e-3));
    // Sharper than one picture can bear: the next ones make up for it.
    return texture(uTwigs, vec3(uv, floor(tint.z + 0.001)), -1.0);
}

bool is_air(vec4 tint) {
    float fine;
    float cover = twig(tint, fine).a, blur = smoothstep(-0.5, 1.2, fine);
    float chance = fract(52.9829189 * fract(dot(gl_FragCoord.xy + 5.588 * mod(uTurn, 64.0), vec2(0.06711056, 0.00583715))));
    return cover * (1.0 + 0.15 * blur) < mix(0.42, 0.03 + 0.94 * chance, blur);
}
