// What a thing in the winter woods is, as conifers.rs and bare.rs number
// them, and how much of a point it covers there.
const int SNOW = 0, NEEDLE = 1, SPRAY = 2, SPRUCE = 3, PINE = 4, BIRCH = 5, TWIG = 6, STONE = 7, STRAW = 8, LEAF = 9, BERRY = 12;

float needled(int kind, vec3 tint, vec3 here) {
    float v = tint.x, side_ = abs(v), own = tint.y, along = tint.z;
    if (kind == SNOW) {
        // It ends in lumps and gaps, but where it is no more than a line.
        if (side_ < 0.55 || tint.z < 0.022) return 1.0;
        float lumps = 0.62 * block(here * 2.3).g + 0.38 * block(here * 6.7).g;
        return smoothstep(0.0, 0.07, lumps + 0.62 - side_ * 0.68);
    }
    if (kind == NEEDLE) {
        // Needles point forward, one beside the other; from far off only
        // how thick they stand is left of them.
        float q = along * 190.0 - side_ * 3.4 + (v > 0.0 ? 0.5 : 0.0) + own * 9.0, wide = fwidth(q);
        float long_ = 0.80 + 0.20 * hash(vec2(floor(q), own));
        float one = smoothstep(0.34 + wide * 0.5, 0.34 - wide * 0.5, abs(fract(q) - 0.5) + 0.20 * side_);
        float some = mix(one, 0.62, clamp(wide * 1.5 - 0.35, 0.0, 1.0)) * smoothstep(long_, long_ - 0.22, side_);
        return max(some, smoothstep(0.10, 0.05, side_));
    }
    if (kind == SPRAY) {
        // Twigs to both sides, each with a brush of needles on it.
        float q = along * 10.5 - side_ * 1.5 + (v > 0.0 ? 0.43 : 0.0) + own * 7.0, cell = floor(q);
        float luck = hash(vec2(cell, own + (v > 0.0 ? 3.0 : 0.0)));
        float long_ = 0.55 + 0.45 * luck;
        float brush = smoothstep(0.50, 0.30, abs(fract(q) - 0.5) + 0.22 * side_ + 0.12 * (hash(vec2(floor(along * 160.0), floor(v * 34.0))) - 0.5));
        return max(brush * smoothstep(long_, long_ - 0.10, side_), smoothstep(0.30, 0.16, side_));
    }
    return 1.0;
}
