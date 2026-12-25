// A strip of the map of the clouds: every point is a ray through them.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform float uTurn;

const int STEPS = 90;

float past(float x, float from) {
    return clamp((x - from) / (1.0 - from), 0.0, 1.0);
}

float dense(vec3 p, bool close) {
    float high = (p.z - BASE) / (TOP - BASE);
    if (high < 0.0 || high > 1.0) return 0.0;
    p.xy -= WIND * uSecs;
    // Where there are any, and how high they are piled.
    vec4 lie = textureLod(uBlock, vec3(p.xy / WIDE, 0.37), 0.0);
    float cover = smoothstep(COVER, COVER + 0.30, 0.72 * lie.b + 0.28 * lie.a);
    if (cover <= 0.0) return 0.0;
    float mass = body(high, cover) * sqrt(cover);
    if (mass <= 0.0) return 0.0;
    vec3 at = p / BILLOW + vec3(0.0, 0.0, 0.0009 * uSecs);
    float d = past(textureLod(uBlock, at, 0.0).r, 1.0 - mass) * smoothstep(0.0, 0.25, mass);
    if (d <= 0.0) return 0.0;
    if (close) {
        // Heaps on the heaps, and torn below.
        float fine = textureLod(uBlock, p / FRAY - vec3(0.0, 0.0, 0.004 * uSecs), 0.0).g;
        float finer = textureLod(uBlock, p / (0.31 * FRAY), 0.0).g;
        d = past(d, (1.0 - mix(fine, finer, 0.36)) * TORN);
    }
    return d < 0.035 ? 0.0 : clamp(d * (1.0 + 2.4 * d), 0.0, 1.0);
}

float lobe(float c, float g) {
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
}

void main() {
    float around = (vUv.x * 2.0 - 1.0) * uSpan.x;
    float up = max(vUv.y * uSpan.y, 0.004);
    vec3 dir = vec3(sin(around) * cos(up), cos(around) * cos(up), sin(up));

    float from = BASE / dir.z, to = TOP / dir.z;
    // Low over the horizon the air has them.
    float clear = exp(-from / CLEAR) * smoothstep(0.012, 0.075, dir.z);
    clear *= 1.0 - PARTED * smoothstep(0.982, 0.9985, dot(dir, uSun));
    if (clear < 0.004) {
        oColor = vec4(0.0);
        return;
    }
    to = min(to, from + 15000.0);
    float stride = (to - from) / float(STEPS);
    // In long strides where there is nothing, in short ones through a cloud.
    float close = min(stride, 26.0);
    float at = from + stride * hash(gl_FragCoord.xy * 0.731 + 5.588 * uTurn);

    float toward = dot(dir, uSun);
    float glow = 0.60 * lobe(toward, 0.25) + 0.40 * lobe(toward, 0.72);
    glow = 0.45 + 0.40 * glow;
    float left = 1.0;
    vec3 sum = vec3(0.0);
    float inside = 0.0;
    for (int i = 0; i < 3 * STEPS && left > 0.02 && at < to; i++) {
        vec3 p = dir * at;
        if (inside <= 0.0) {
            if (dense(p, false) <= 0.0) {
                at += stride;
                continue;
            }
            inside = 6.0;
            at -= stride - close * hash(gl_FragCoord.xy + uTurn);
            continue;
        }
        float d = dense(p, true);
        if (d > 0.0) {
            float before = 0.0, step_ = 38.0, gone = 0.0;
            for (int k = 0; k < 6; k++) {
                gone += step_;
                before += dense(p + uSun * gone, k < 2) * step_;
                step_ *= 1.7;
            }
            before *= THICK;
            // Light that got lost once finds its way out again some.
            float lit = 0.72 * exp(-before) + 0.28 * exp(-0.22 * before);
            lit *= 1.0 - 0.55 * exp(-d * 5.0);
            float high = clamp((p.z - BASE) / (TOP - BASE), 0.0, 1.0);
            vec3 shade = mix(SHADE_LOW, SHADE_HIGH, sqrt(high)) * 0.62;
            if (FOLDS > 0.0) {
                // What of the sky above gets down between the heaps.
                float above = 34.0 * dense(p + vec3(-9.0, -12.0, 26.0), true) + 140.0 * dense(p + vec3(-32.0, -40.0, 105.0), false);
                shade *= mix(1.0, 0.36 + 0.92 * exp(-0.030 * above), FOLDS);
            }
            vec3 light = CLOUDLIGHT * lit * glow + shade;
            float through = exp(-d * THICK * close);
            sum += left * (1.0 - through) * light;
            left *= through;
            inside = 6.0;
        }
        inside -= 1.0;
        at += close;
    }
    float covers = (1.0 - left) * clear;
    sum *= clear;
    sum = sqrt(clamp(sum / 3.0, 0.0, 1.0)) + (dither(gl_FragCoord.xy * 1.7) - 0.5) / 255.0;
    oColor = vec4(sum, covers);
}
