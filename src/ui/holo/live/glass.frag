// The pane: the view behind it out of focus, and water on it. In every drop
// there is the whole view again, on its head.
void main() {
    vec2 at = gl_FragCoord.xy / uSize;
    vec2 dot_ = 1.0 / uSize;
    vec3 soft = textureLod(uPlateB, at, 0.0).rgb;
    float wiped = clamp(texture(uPlateD, at).r, 0.0, 1.0);
    // The glass is misted, but for where drops have run.
    vec3 misted = mix(soft, vec3(0.44, 0.58, 0.72), 0.09) + 0.012 * (hash(gl_FragCoord.xy) - 0.5);
    vec3 c = mix(misted, soft * vec3(0.93, 0.97, 1.0), wiped);
    // Rain that falls behind it, too near to be in focus.
    for (int i = 0; i < 2; i++) {
        float n = float(i), many = 46.0 + 34.0 * n;
        vec2 q = vec2((at.x - 0.5) * uSize.x / uSize.y + 0.045 * at.y, at.y) * vec2(many, 1.7 + 0.7 * n);
        float lane = floor(q.x);
        q.y += uSecs * (3.3 + 1.2 * n) * (0.9 + 0.2 * hash(vec2(lane, n))) + 17.0 * hash(vec2(lane, n + 4.0));
        float on = step(0.58, hash(vec2(lane, floor(q.y) + 9.0 * n)));
        float streak = smoothstep(0.5, 0.0, abs(fract(q.x) - 0.5)) * smoothstep(0.0, 0.45, fract(q.y)) * smoothstep(1.0, 0.55, fract(q.y));
        c += vec3(0.017, 0.022, 0.027) * streak * on;
    }
    vec4 w = textureLod(uPlateC, at, 0.0);
    // Under a drop the glass is a little darker.
    float shade = textureLod(uPlateC, at + vec2(0.0, 5.0) * dot_, 0.0).r;
    c *= 1.0 - 0.13 * smoothstep(0.10, 0.45, shade);
    const float EDGE = 0.22;
    float in_ = smoothstep(EDGE - 0.05, EDGE + 0.07, w.r);
    if (in_ > 0.0) {
        float e = 1.0;
        vec2 slope = vec2(textureLod(uPlateC, at + vec2(e, 0.0) * dot_, 0.0).r - textureLod(uPlateC, at - vec2(e, 0.0) * dot_, 0.0).r,
                          textureLod(uPlateC, at + vec2(0.0, e) * dot_, 0.0).r - textureLod(uPlateC, at - vec2(0.0, e) * dot_, 0.0).r) / (2.0 * e);
        float size = w.g / max(w.r, 1e-4) * uSize.y;
        // Like a lens: flat in the middle, steep at its edge.
        float high = clamp((w.r - EDGE) / (1.0 - EDGE), 0.0, 1.0);
        vec2 lean = -slope * size * 0.95;
        float steep = min(length(lean), 1.0);
        lean = lean / max(length(lean), 1e-4) * steep;
        vec2 there = vec2(0.5) + (at - 0.5) * 0.55 - lean * vec2(0.42, 0.52) + vec2(0.0, 0.02);
        vec3 seen = textureLod(uPlateA, clamp(there, 0.01, 0.99), 0.0).rgb;
        seen = mix(seen, textureLod(uPlateB, clamp(there, 0.01, 0.99), 0.0).rgb, 0.35);
        seen = pow(seen, vec3(1.12)) * 1.10;
        // Its rim is dark but for where the sky comes in below.
        float rim = smoothstep(0.42, 1.0, steep) * (1.0 - high * 0.6);
        seen *= 1.0 - 0.62 * rim * smoothstep(-0.75, 0.55, lean.y);
        seen += vec3(0.34, 0.42, 0.48) * rim * smoothstep(0.35, 0.95, -lean.y) * 0.75;
        float shine = smoothstep(0.30, 0.10, length(lean - vec2(-0.40, 0.46))) * smoothstep(2.0, 6.0, size);
        seen += vec3(0.80, 0.88, 0.95) * shine * 0.72;
        c = mix(c, seen, in_ * mix(0.75, 1.0, smoothstep(1.0, 4.0, size)));
    }
    oColor = vec4(c, 1.0);
}
