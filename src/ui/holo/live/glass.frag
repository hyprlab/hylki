// The pane: the view behind it out of focus, and water on it. In every drop
// there is the whole view again, on its head.

// How high the water stands at a place, in dots: as drops, and as the thread
// behind one. Below 0 there is none.
vec2 stands(vec2 at) {
    vec3 w = textureLod(uPlateC, at, 0.0).rgb;
    float drop = w.r > 1e-4 ? w.g / w.r * (0.95 * sqrt(w.r) - 0.45) : -0.01;
    return vec2(drop, w.b - 0.01) * uSize.y;
}

// What is seen through water that leans that way.
vec3 through(vec2 at, vec2 lean, float size) {
    float steep = length(lean);
    // Flat in the middle, the more so the larger it is, and steep at its rim.
    float flat_ = mix(0.55, 0.30, smoothstep(6.0, 26.0, size));
    vec2 bent = lean * (flat_ + (1.0 - flat_) * steep * steep);
    vec2 there = clamp(vec2(0.5, 0.52) + (at - 0.5) * 0.50 - bent * vec2(0.44, 0.50), 0.01, 0.99);
    vec3 seen = mix(textureLod(uPlateA, there, 0.0).rgb, textureLod(uPlateB, there, 0.0).rgb, 0.30);
    seen = pow(seen, vec3(1.15)) * 1.12;
    // Above, its rim turns the light away; below, it gathers the sky.
    float rim = smoothstep(0.55, 1.0, steep);
    float up = lean.y / max(steep, 1e-3);
    seen *= 1.0 - rim * mix(0.30, 0.74, smoothstep(-0.5, 0.7, up));
    seen += vec3(0.30, 0.39, 0.46) * smoothstep(0.45, 0.85, steep) * smoothstep(1.02, 0.90, steep) * smoothstep(0.15, 0.95, -up);
    return seen;
}

void main() {
    vec2 at = gl_FragCoord.xy / uSize;
    vec2 dot_ = 1.0 / uSize;
    vec2 pane = vec2((at.x - 0.5) * uSize.x / uSize.y, at.y);
    vec3 soft = textureLod(uPlateB, at, 0.0).rgb;
    float wiped = smoothstep(0.0, 1.0, textureLod(uPlateD, at, 0.0).r);
    // The glass is misted, but for where drops have run.
    vec3 misted = mix(soft, vec3(0.46, 0.60, 0.73), 0.13) + 0.012 * (hash(gl_FragCoord.xy) - 0.5);
    vec3 c = mix(misted, soft * vec3(0.86, 0.92, 0.97), wiped);
    // Rain that falls behind it, too near to be in focus.
    for (int i = 0; i < 3; i++) {
        float n = float(i), many = 34.0 + 31.0 * n;
        vec2 q = vec2(pane.x + (0.030 + 0.012 * n) * at.y, at.y) * vec2(many, 1.3 + 0.8 * n);
        float lane = floor(q.x);
        q.y += uSecs * (3.6 + 1.5 * n) * (0.85 + 0.3 * hash(vec2(lane, n))) + 17.0 * hash(vec2(lane, n + 4.0));
        vec2 own = hash2(vec2(lane, floor(q.y) + 9.0 * n));
        float wide = 0.10 + 0.13 * own.y;
        float streak = smoothstep(wide, 0.0, abs(fract(q.x) - mix(0.25, 0.75, fract(own.y * 7.0)))) * smoothstep(0.0, 0.5, fract(q.y)) * smoothstep(1.0, 0.6, fract(q.y));
        c += vec3(0.020, 0.025, 0.030) * streak * step(0.62, own.x);
    }
    // The mist itself is beads, too fine to run.
    for (int i = 0; i < 2; i++) {
        float grain = 0.0042 + 0.0021 * float(i);
        vec2 q = turn(0.6 + 1.3 * float(i)) * pane / grain;
        vec2 own = hash2(floor(q) + 40.0 + 9.0 * float(i));
        float bead = grain * mix(0.10, 0.27, own.x * own.x);
        vec2 in_bead = (fract(q) - 0.5 - 0.5 * (hash2(floor(q) + 7.0) - 0.5)) * grain / bead * turn(0.6 + 1.3 * float(i));
        float far = length(in_bead), line = 0.8 * dot_.y / bead;
        float there = smoothstep(1.0 + line, 1.0 - line, far) * smoothstep(0.7, 1.6, bead * uSize.y) * step(own.y, 0.55) * (1.0 - wiped);
        c += there * vec3(0.15, 0.17, 0.18) * (-0.8 * in_bead.y * far - 0.03);
    }

    vec4 w = textureLod(uPlateC, at, 0.0);
    // Under a drop the glass is a little darker, and light falls through it.
    float under = 1.9 * sqrt(textureLod(uPlateC, at + vec2(0.0, 0.0030), 0.0).r) - 0.9;
    c *= 1.0 - 0.20 * smoothstep(-0.55, 0.35, under);
    vec2 high = stands(at);
    float size = w.g / max(w.r, 1e-4) * uSize.y;
    // The thread flows into the drop: no corner where they meet.
    float round_ = clamp(0.16 * size, 0.6, 5.0);
    float meet = max(round_ - abs(high.x - high.y), 0.0);
    float top = max(high.x, high.y) + meet * meet / (4.0 * round_);
    float in_ = smoothstep(-0.65, 0.65, top);
    if (in_ > 0.0) {
        vec2 e = vec2(1.0, 0.0);
        vec2 dx = stands(at + e.xy * dot_) - stands(at - e.xy * dot_), dy = stands(at + e.yx * dot_) - stands(at - e.yx * dot_);
        // The thread is so flat that it hardly bends the light.
        float thin = smoothstep(-round_, round_, high.y - high.x);
        vec2 lean = -0.5 * mix(vec2(dx.x, dy.x), 0.5 * vec2(dx.y, dy.y), thin);
        size = mix(size, 4.0, thin);
        lean /= pow(1.0 + pow(length(lean), 4.0), 0.25);
        vec3 seen = through(at, lean * 1.18, size);
        // The sky on its skin.
        float shine = smoothstep(0.24, 0.06, length((lean - vec2(-0.36, 0.52)) * vec2(1.0, 1.35))) * smoothstep(2.5, 8.0, size);
        seen += vec3(0.78, 0.87, 0.95) * shine * 0.62;
        seen += vec3(0.16, 0.20, 0.23) * smoothstep(0.30, 0.0, length(lean - vec2(0.42, -0.42))) * smoothstep(5.0, 12.0, size);
        c = mix(c, seen, in_ * mix(0.70, 1.0, smoothstep(1.0, 4.0, size)));
    }
    oColor = vec4(c, 1.0);
}
