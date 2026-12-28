// A strip of the map of the sky: every point is a ray through fair weather
// clouds, flat below where the air begins to give up its water, and heaped
// above as high as the warm ground has driven them.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;
uniform highp sampler3D uBlock;       // red billows, green frayed edges
uniform float uSecs;
uniform float uTurn;

// How often it looks, along the ray, toward the sun, and for where a cloud
// begins.
#ifdef LEAN
const int STEPS = 64, SUNS = 4, FINDS = 3;
const float FIRST = 34.0, WIDER = 2.1, CLOSE = 34.0;
#else
const int STEPS = 150, SUNS = 7, FINDS = 4;
const float FIRST = 20.0, WIDER = 1.72, CLOSE = 15.0;
#endif

const float THICK = 0.030, FEW = 0.654;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// `fine`: 0 only whether there may be any, 1 its heaps, 2 down to the wisps.
float dense(vec3 p, int fine) {
    float z = p.z - BASE;
    if (z <= 0.0 || p.z >= TOP) return 0.0;
    float far = length(p);
    p.xy -= WIND * uSecs;
    vec4 wide = textureLod(uBlock, vec3(p.xy / 7400.0 + vec2(0.31, 0.02), 0.37), 1.0), mid = textureLod(uBlock, vec3(p.xy / 2700.0 + 0.41, 0.11 + z / 5200.0), 2.0);
    // How high they reach there, below nothing where there are none, so that
    // no crumbs are left beside them.
    float heap = (0.60 * wide.b + 0.40 * mid.a - FEW) / 0.115;
    float high = heap * (heap > 0.0 ? 640.0 : 1100.0);
    high = min(high, 760.0 + 0.10 * high);
    float inside = min(0.80 * z + 26.0, high - z);
    if (inside < -330.0) return 0.0;
    // Their undersides are flat, their heads are like cauliflower.
    float up = smoothstep(20.0, 300.0, z), more = 0.22 + 0.78 * up;
    vec3 q = p - vec3(0.0, 0.0, 1.6 * uSecs);
    float d = inside + 460.0 * more * (textureLod(uBlock, q / vec3(1700.0, 1700.0, 1500.0), 0.0).r - 0.56);
    if (fine == 0) return smoothstep(-60.0, 60.0, d + 60.0);
    d += 230.0 * more * (textureLod(uBlock, q / 610.0 + 0.3, 0.0).r - 0.52);
    if (fine > 1) {
        // Wisps finer than a point of the map are left out: they would be
        // specks.
        vec2 seen = smoothstep(vec2(9000.0, 19000.0), vec2(3500.0, 8000.0), vec2(far));
        d += 105.0 * (0.35 + 0.65 * up) * seen.y * (textureLod(uBlock, q / 270.0 + 0.7, 0.0).g - 0.48);
        d += 46.0 * seen.x * (textureLod(uBlock, q / 96.0, 0.0).g - 0.48);
    }
    // Torn below, hard at the top.
    return smoothstep(0.0, mix(120.0, 46.0, up), d);
}

float lobe(float c, float g) {
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
}

// Ice that the wind has drawn out into threads.
float cirrus(vec3 dir) {
    vec2 p = dir.xy / dir.z * 8600.0 - 1.4 * WIND * uSecs;
    vec2 bend = vec2(textureLod(uBlock, vec3(p / 47000.0, 0.2), 0.0).b, textureLod(uBlock, vec3(p / 39000.0, 0.7), 0.0).a) - 0.5;
    p = mat2(0.80, 0.60, -0.60, 0.80) * (p + 3600.0 * bend);
    float sum = 0.0, part = 0.5, size = 1.0;
    for (int i = 0; i < 5; i++) {
        sum += part * textureLod(uBlock, vec3(p * vec2(0.16, 1.0) * size / 10800.0, 0.15 + 0.2 * float(i)), 0.0).a;
        part *= 0.55;
        size *= 2.17;
    }
    return smoothstep(0.50, 0.92, sum / 0.98 + 0.06) * smoothstep(0.46, 0.70, textureLod(uBlock, vec3(p / 56000.0, 0.55), 0.0).b);
}

void main() {
    float around = (vUv.x * 2.0 - 1.0) * SPAN.x, up = max(vUv.y * vUv.y * SPAN.y, 0.0035);
    vec3 dir = vec3(sin(around) * cos(up), cos(around) * cos(up), sin(up));
    float toward = dot(dir, SUN);

    float from = BASE / dir.z, to = min(TOP / dir.z, BASE / dir.z + 16000.0);
    float stride = min((to - from) / float(STEPS), 24000.0 / float(STEPS)), at = from + stride * hash(gl_FragCoord.xy * 0.731 + 5.588 * uTurn);
    float close = min(stride, CLOSE * (1.0 + 0.000073 * from));
    float ahead_ = 0.52 + 0.30 * lobe(toward, 0.62) + 0.18 * lobe(toward, 0.15), wide_ = 0.72 + 0.28 * lobe(toward, 0.35);
    float left = 1.0, inside = 0.0, middle = 0.0, all = 0.0, done = from;
    vec3 sum = vec3(0.0);
    bool was = false;
    for (int i = 0; i < 6 * STEPS && left > 0.012 && at < to; i++) {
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
            // Where it begins is found out exactly: with steps alone its edge
            // would be all grain.
            if (!was) {
                float out_ = at - close, in_ = at;
                for (int k = 0; k < FINDS; k++) {
                    float half_ = 0.5 * (out_ + in_);
                    if (dense(dir * half_, 2) > 0.0) in_ = half_;
                    else out_ = half_;
                }
                at = in_ + 0.35 * close;
                p = dir * at;
                d = dense(p, 2);
            }
            float before = 0.0, step_ = FIRST, gone = 0.0;
            for (int k = 0; k < SUNS; k++) {
                before += dense(p + SUN * (gone + 0.5 * step_), k < 4 ? 1 : 0) * step_ * (k < 4 ? 1.0 : 0.7);
                gone += step_;
                step_ *= WIDER;
            }
            before *= THICK;
            float high = clamp((p.z - BASE) / 1000.0, 0.0, 1.0);
            // Straight through, and thrown about once and more often: each
            // time it gets farther, and forgets where it came from.
            float lit = 0.66 * exp(-before) * ahead_ + 0.24 * exp(-0.20 * before) * wide_ + 0.10 * exp(-0.045 * before);
            lit *= 1.0 - 0.45 * exp(-d * 6.0);
            // Of the sky above, what gets down between the heaps; from below,
            // what the green land gives back.
            float above = 22.0 * dense(p + vec3(-8.0, -10.0, 24.0), 1) + 95.0 * dense(p + vec3(-24.0, -30.0, 90.0), 1);
            float free_ = 0.34 + 0.66 * exp(-0.013 * above);
            vec3 all_round = SKYFALL * vec3(1.12, 1.00, 0.88) * mix(0.62, 1.22, high) * free_ + vec3(0.150, 0.165, 0.130) * (1.0 - high);
            vec3 light = SUNBEAM * 0.262 * lit + all_round;
            float through = exp(-d * THICK * close * 1.35);
            sum += left * (1.0 - through) * light;
            middle += left * (1.0 - through) * at;
            all += left * (1.0 - through);
            left *= through;
            inside = 7.0;
        }
        was = d > 0.0;
        inside -= 1.0;
        at += close;
        done = at;
    }
    // Low over the horizon the air has them.
    float far = all > 0.0 ? middle / all : from, covers = 1.0 - left, low = smoothstep(0.004, 0.034, dir.z);
    vec3 clear = exp(-far / 30000.0 * vec3(0.72, 1.0, 1.4));
    sum = sum * clear + haze(dir) * covers * (1.0 - clear);
    covers *= low;
    sum *= low;
    float ice = cirrus(dir) * smoothstep(0.05, 0.20, dir.z);
    vec3 iced = SUNBEAM * (0.060 * lobe(toward, 0.55) + 0.080) + 0.5 * SKYFALL;
    ice *= 0.40;
    oColor = vec4(sum + iced * ice * (1.0 - covers), covers + (1.0 - covers) * ice * 0.75);
#ifdef LEAN
    // Its map has but a byte for each color.
    oColor.rgb = sqrt(clamp(oColor.rgb / 5.0, 0.0, 1.0)) + (hash(gl_FragCoord.xy * 1.7) - 0.5) / 255.0;
#endif
}
