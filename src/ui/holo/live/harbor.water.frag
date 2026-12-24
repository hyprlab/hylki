// The harbor: every light in it is drawn long by the waves.
in vec3 vAt;

vec2 slope(vec2 p, float far) {
    vec2 a = block(vec3(p / vec2(19.0, 11.0) + vec2(0.010, 0.022) * uSecs, 0.030 * uSecs)).ga - 0.45;
    vec2 b = block(vec3(p.yx / vec2(5.2, 7.4) + vec2(0.036, -0.021) * uSecs, 0.050 * uSecs + 0.4)).ga - 0.45;
    vec2 c = block(vec3(p / vec2(1.9, 1.5) + vec2(-0.07, 0.09) * uSecs, 0.3)).ga - 0.45;
    return a * 0.55 + b * 0.55 * exp(-far / 260.0) + c * 0.42 * exp(-far / 60.0);
}

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec2 at = gl_FragCoord.xy / uSize;
    vec2 lean = slope(vAt.xy, far);
    float graze = 0.05 + 0.95 * pow(1.0 - clamp(-dir.z, 0.0, 1.0), 5.0);
    // Looked at from low down a wave throws a light far toward the eye and
    // hardly to a side.
    float horizon = 0.5 - 0.5 * dot(uAhead.z * vec3(0.0, 0.0, 1.0), vec3(0.0, 0.0, 1.0)) / length(uUp) / max(uUp.z / length(uUp), 0.1);
    float down = max(horizon - at.y, 0.0);
    vec3 sum = vec3(0.0);
    float all = 0.0, start = 0.55 * (hash(gl_FragCoord.xy) - 0.5);
    for (int i = -5; i <= 5; i++) {
        float t = (float(i) + start) / 5.0, w = exp(-t * t * 1.7);
        vec2 q = at + vec2(lean.x * 0.020, lean.y * 0.115) * (0.35 + 2.2 * down) + vec2(0.0, t * (0.010 + 0.26 * down));
        q.y = min(q.y, horizon + 0.004);
        vec3 c = textureLod(uPlateA, clamp(q, 0.002, 0.998), 0.0).rgb;
        sum += c * c * w;
        all += w;
    }
    vec3 c = sum / all;
    // Crests catch more of it than the hollows.
    float crest = clamp(0.62 + 1.25 * (lean.y + 0.35 * lean.x), 0.10, 1.75);
    c = c * mix(1.0, crest, smoothstep(0.0, 0.06, down)) * (0.42 + 0.80 * graze) * 1.45;
    // The colors last longer in it than the white.
    float gray = dot(c, vec3(0.30, 0.50, 0.20));
    c = max(mix(vec3(gray), c, 1.75), 0.0) * mix(vec3(0.62, 0.86, 1.25), vec3(1.0), clamp(gray * 3.0, 0.0, 1.0));
    c += vec3(0.0030, 0.0085, 0.022) * (0.6 + 0.8 * crest);
    oColor = vec4(sqrt(clamp(c, 0.0, 1.0)) + (hash(gl_FragCoord.xy + 9.0) - 0.5) / 255.0, 1.0);
}
