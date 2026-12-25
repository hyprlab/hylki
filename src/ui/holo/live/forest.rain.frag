uniform float uRain;     // how hard it rains, up to 1

// Light that comes down through the gap in shafts, soft rain in it, and
// drops that fall from the leaves.
void main() {
    vec2 at = gl_FragCoord.xy / uSize;
    vec3 dir = normalize(vDir);
    float room = uSize.x / uSize.y;
    vec2 q = vec2(dir.x / dir.y, dir.z / dir.y);
    // The shafts all come from one place above the picture.
    vec2 from = vec2(0.42, 1.75), way = q - from;
    float a = atan(way.x, -way.y);
    float shaft = smoothstep(0.42, 0.80, block(vec3(a * 1.15 + 0.0022 * uSecs, 0.3, 0.0035 * uSecs)).b) * 0.7
                + smoothstep(0.45, 0.85, block(vec3(a * 3.1 - 0.0030 * uSecs, 0.7, 0.2)).b) * 0.4;
    shaft *= smoothstep(-0.42, 0.55, q.y) * exp(-pow((q.x - 0.06) * 1.35, 2.0));
    vec3 light = vec3(0.60, 0.80, 0.58) * shaft * (0.34 - 0.10 * uRain);
    float cover = 0.0;
    for (int i = 0; i < 4; i++) {
        float n = float(i), off = 1.6 + 1.9 * n;
        vec2 p = vec2(q.x * off + 0.05 * q.y * off, q.y * off);
        vec2 size = vec2(0.055 + 0.012 * n, 0.85);
        vec2 g = p / size;
        float lane = floor(g.x), h = hash(vec2(lane, n));
        g.y += uSecs * (5.2 + 1.4 * h) + 11.0 * h;
        vec2 cell = vec2(lane, floor(g.y));
        // The fewer there are, the more are none.
        float there = smoothstep(0.0, 0.04, hash(cell + 5.0 * n) - 1.0 + 0.36 * uRain);
        if (there <= 0.0) continue;
        float d = abs(fract(g.x) - 0.2 - 0.6 * hash(cell + 2.0)) * size.x, pixel = 2.0 * length(uUp) / uSize.y * off;
        float wide = 0.0016 + 0.0012 * off * 0.4;
        float f = fract(g.y), long_ = 0.20 + 0.18 * h;
        float streak = smoothstep(wide + pixel, wide * 0.3, d) * clamp(wide / pixel * 1.6, 0.2, 1.0) * smoothstep(0.0, 0.03, f) * smoothstep(long_, long_ * 0.3, f);
        cover += streak * there * (0.42 - 0.06 * n);
    }
    // Heavy drops from the tips, each from a place of its own.
    for (int i = 0; i < 9; i++) {
        float n = float(i), beat = uSecs * (0.21 + 0.05 * fract(n * 0.37)) + 0.618 * n;
        vec2 h = hash2(vec2(n, floor(beat)));
        float x = (h.x * 2.0 - 1.0) * 0.95, since = fract(beat) / 0.24;
        float y = 0.55 * h.y + 0.10 - 1.5 * since * since;
        vec2 d = (q - vec2(x, y)) * vec2(1.0, 0.24 + 0.05 / (0.2 + since));
        cover += smoothstep(0.0042, 0.0012, length(d)) * 0.85 * step(since, 1.0);
    }
    cover = min(cover, 0.9);
    light += vec3(0.86, 0.96, 0.92) * cover;
    oColor = vec4(light, clamp(cover + shaft * 0.06, 0.0, 1.0));
}
