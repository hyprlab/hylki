// Spruces under snow, as the winter scenes have them.

// How far off a spruce is that stands at nothing, `tall` meters high. Its
// boughs hang in tiers, each with its own.
float spruce(vec3 p, float tall, float seed) {
    float r = length(p.xy), wide = 0.27 * tall;
    float around_ = max(dot(vec2(r, p.z - tall), normalize(vec2(tall, wide + 0.25))), -p.z - 0.1);
    if (around_ > 0.5) return around_ - 0.15;
    float d = max(r - 0.017 * tall * (1.05 - p.z / tall), p.z - tall);
    float gap = tall / (tall > 7.0 ? 20.0 : 15.0), k = floor(p.z / gap), a = atan(p.y, p.x) / TAU;
    for (int i = 0; i < 5; i++) {
        float tier = k + float(i), z = (tier + 0.3) * gap, t = z / tall;
        if (t > 0.99 || t < 0.07) continue;
        float many = tall > 7.0 ? 9.0 : 7.0, on = (a + tier * 0.381 + seed) * many, which = floor(on);
        float luck_ = hash(vec2(mod(which, many) + 3.0 * tier, seed * 17.0));
        float long_ = (wide * pow(1.0 - t, 0.80) + 0.02 * tall) * (0.68 + 0.42 * luck_);
        float off = (fract(on) - 0.5) * TAU / many;
        vec3 q = vec3(r * cos(off), r * sin(off), p.z - z);
        float x = clamp(q.x / long_, 0.0, 1.2);
        q.z += long_ * (0.16 * x + 0.36 * x * x) - gap * 0.15;
        float half_ = long_ * 0.36 * sqrt(max(1.0 - x, 0.0)) * (0.35 + x) + 0.01;
        // It hangs at its sides too.
        q.z += 0.55 * q.y * q.y / half_;
        float thick = gap * (0.30 * (1.0 - 0.75 * x) + 0.05);
        d = min(d, length(vec3(max(q.x - long_, 0.0), max(abs(q.y) - half_, 0.0), max(abs(q.z) - thick * 0.4, 0.0))) - thick * 0.6);
    }
    float fringe = 0.6 * block(p * 1.9 + seed).g + 0.4 * block(p * 5.3 + seed).g;
    return (d - 0.075 * min(0.12 * tall, 1.0) * (fringe - 0.4)) * 0.62;
}

// Needles, or what lies on them.
vec3 needles(vec3 p, vec3 n, float much) {
    float lies = smoothstep(-0.18, 0.22, n.z + 0.55 * (block(p * 2.3).g - 0.45) + 0.45 * (block(p * 7.1).g - 0.45) + much);
    return mix(mix(vec3(0.012, 0.030, 0.020), vec3(0.040, 0.075, 0.042), block(p * 3.7).g), vec3(0.86, 0.89, 0.94), lies);
}
