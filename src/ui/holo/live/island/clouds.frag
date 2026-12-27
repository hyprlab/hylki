// A strip of the map of the sky: every point is a ray through a deck of
// clouds the low sun shines into from the side, and the ice high above it.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;
uniform highp sampler3D uBlock;       // red billows, green frayed edges
uniform float uSecs;
uniform float uTurn;

const float THICK = 0.0105, COVER = 0.475;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float past(float x, float from) {
    return clamp((x - from) / (1.0 - from), 0.0, 1.0);
}

// `fine`: 0 only whether there is any, 1 its heaps, 2 down to the wisps.
float dense(vec3 p, int fine) {
    float high = (p.z - BASE) / (TOP - BASE);
    if (high <= 0.0 || high >= 1.0) return 0.0;
    // Wisps finer than a point of the map are left out: they would be specks.
    vec2 seen = smoothstep(vec2(9500.0, 17000.0), vec2(3800.0, 8000.0), vec2(length(p)));
    p.xy -= WIND * uSecs;
    vec4 wide = textureLod(uBlock, vec3(p.xy / 31000.0 + 0.13, 0.37), 0.0), mid = textureLod(uBlock, vec3(p.xy / 9300.0 + 0.41, 0.11), 0.0);
    float cover = smoothstep(COVER, COVER + 0.36, 0.56 * wide.b + 0.30 * mid.a + 0.14 * mid.b);
    // Around the sun it has burned off to a thin veil.
    cover *= mix(1.0, 0.45, smoothstep(0.9880, 0.9990, dot(normalize(p + vec3(WIND * uSecs, 0.0)), SUN)));
    if (cover <= 0.0) return 0.0;
    // Flat below, and heaped the higher the more there is of it.
    float top = 0.30 + 0.70 * cover * cover;
    float body = smoothstep(0.0, 0.13, high) * (1.0 - smoothstep(0.35 * top, top, high));
    vec4 heaps = textureLod(uBlock, p / vec3(3900.0, 3300.0, 2500.0), 0.0);
    float room = body * (0.34 + 0.62 * cover);
    // Where there is next to none of it even the highest heap is thin, or it
    // would end as if cut off.
    float d = past(heaps.r * 0.80 + 0.20 * heaps.b, 1.0 - room) * smoothstep(0.04, 0.34, room) * smoothstep(0.0, 0.16, cover);
    if (d <= 0.012 || fine == 0) return max(d - 0.012, 0.0);
    float torn = 0.62 * textureLod(uBlock, p / 1130.0 + 0.3, 0.0).g;
    if (fine > 1) torn = 0.56 * torn / 0.62 + 0.31 * mix(0.5, textureLod(uBlock, p / 410.0, 0.0).g, seen.y) + 0.13 * mix(0.5, textureLod(uBlock, p / 137.0 + 0.7, 0.0).g, seen.x);
    d = past(d, (1.0 - torn) * mix(0.62, 0.40, high) * mix(0.55, 1.0, cover));
    return clamp(d * (0.7 + 1.9 * d), 0.0, 1.0);
}

float lobe(float c, float g) {
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
}

// Ice that the wind has drawn out into threads.
vec2 cirrus(vec3 dir) {
    vec2 p = dir.xy / dir.z * 8200.0 - 2.5 * WIND * uSecs;
    vec2 bend = vec2(textureLod(uBlock, vec3(p / 41000.0, 0.2), 0.0).b, textureLod(uBlock, vec3(p / 37000.0, 0.7), 0.0).a) - 0.5;
    p += 3200.0 * bend;
    p = mat2(0.86, 0.51, -0.51, 0.86) * p;
    float sum = 0.0, part = 0.5, size = 1.0;
    for (int i = 0; i < 5; i++) {
        sum += part * textureLod(uBlock, vec3(p * vec2(0.18, 1.0) * size / 9800.0, 0.15 + 0.2 * float(i)), 0.0).a;
        part *= 0.55;
        size *= 2.17;
    }
    float where_ = smoothstep(0.42, 0.68, textureLod(uBlock, vec3(p / 52000.0, 0.55), 0.0).b);
    float d = smoothstep(0.50, 0.86, sum / 0.98 + 0.10) * where_;
    return vec2(d * 0.52, d);
}

void main() {
    float around = (vUv.x * 2.0 - 1.0) * SPAN.x, up = max(vUv.y * vUv.y * SPAN.y, 0.0035);
    vec3 dir = vec3(sin(around) * cos(up), cos(around) * cos(up), sin(up));
    float toward = dot(dir, SUN);
    vec3 above = dome(vec3(0.0, -0.5, 0.86));

    float from = BASE / dir.z, to = min(TOP / dir.z, BASE / dir.z + 14000.0);
    const int STEPS = 170;
    float stride = (to - from) / float(STEPS), at = from + stride * hash(gl_FragCoord.xy * 0.731 + 5.588 * uTurn);
    float close = min(stride, 24.0 + 0.0011 * from);
    // Light that is thrown on ahead, and what of it comes back.
    float ahead_ = 0.55 * lobe(toward, 0.78) * 0.30 + 0.45 * lobe(toward, 0.18), wide_ = 0.5 * lobe(toward, 0.40) + 0.5;
    // Gold by the sun, and the farther from it the more of a rose.
    vec3 glow = SUNBEAM * mix(vec3(1.0, 0.36, 0.62), vec3(1.05, 0.53, 0.25), smoothstep(0.84, 0.992, toward));
    float left = 1.0, inside = 0.0, middle = 0.0, all = 0.0, done = from;
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 5 * STEPS && left > 0.015 && at < to; i++) {
        vec3 p = dir * at;
        if (inside <= 0.0) {
            if (dense(p, 0) <= 0.0) {
                at += stride;
                continue;
            }
            inside = 7.0;
            // Back to before it, but not over what was looked through already.
            at = max(at - stride, done) + close * hash(gl_FragCoord.xy + uTurn);
            continue;
        }
        float d = dense(p, 2);
        if (d > 0.0) {
            float before = 0.0, step_ = 34.0, gone = 0.0;
            for (int k = 0; k < 7; k++) {
                vec3 q = p + SUN * (gone + 0.5 * step_);
                before += dense(q, k < 3 ? 1 : 0) * step_ * (k < 3 ? 1.0 : 0.62);
                gone += step_;
                step_ *= 1.75;
            }
            before *= THICK;
            float high = clamp((p.z - BASE) / (TOP - BASE), 0.0, 1.0);
            // Straight through, and thrown about once and more often: each
            // time it gets farther, and forgets where it came from.
            float lit = 0.62 * exp(-before) * ahead_ + 0.30 * exp(-0.32 * before) * wide_ + 0.12 * exp(-0.09 * before);
            // At its very edge there is not enough of it to glow.
            lit *= 1.0 - 0.62 * exp(-d * 9.0);
            // From below comes what the sea and the haze give back.
            vec3 around_ = mix(vec3(0.270, 0.075, 0.215), above * 1.15 + vec3(0.050, 0.025, 0.065), smoothstep(0.0, 0.75, high)) * (0.62 + 0.38 * exp(-3.0 * d));
            vec3 light = glow * lit * 0.235 + around_;
            float through = exp(-d * THICK * close * 1.25);
            sum += left * (1.0 - through) * light;
            middle += left * (1.0 - through) * at;
            all += left * (1.0 - through);
            left *= through;
            inside = 7.0;
        }
        inside -= 1.0;
        at += close;
        done = at;
    }
    // Low over the horizon the air has them.
    float far = all > 0.0 ? middle / all : from, clear = exp(-far / 30000.0) * smoothstep(0.004, 0.030, dir.z);
    float covers = 1.0 - left;
    sum = mix(haze(dir) * covers, sum, clear);
    covers *= mix(0.55, 1.0, clear) * smoothstep(0.006, 0.040, dir.z);
    sum *= mix(0.55, 1.0, clear) * smoothstep(0.006, 0.040, dir.z);
    vec2 ice = cirrus(dir) * smoothstep(0.045, 0.16, dir.z);
    vec3 iced = glow * (0.055 * lobe(toward, 0.55) + 0.052) + 0.35 * above;
    oColor = vec4(sum + iced * ice.x * (1.0 - covers), covers + (1.0 - covers) * ice.x * 0.70);
}
