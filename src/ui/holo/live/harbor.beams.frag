// Searchlights on some roofs. They swing slowly, and not together.
vec2 on_picture(vec3 p) {
    vec3 d = p - uEye;
    return vec2(dot(d, uRight) / dot(uRight, uRight), dot(d, uUp) / dot(uUp, uUp)) / dot(d, uAhead);
}

void main() {
    vec2 at = gl_FragCoord.xy / uSize * 2.0 - 1.0;
    float room = uSize.x / uSize.y;
    const vec3 ROOFS[6] = vec3[6](vec3(-392.0, 800.0, 372.0), vec3(-296.0, 742.0, 292.0), vec3(-168.0, 905.0, 405.0), vec3(128.0, 900.0, 392.0), vec3(352.0, 815.0, 428.0), vec3(262.0, 760.0, 318.0));
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float n = float(i);
        for (int k = 0; k < 2; k++) {
            float side_ = float(k) * 2.0 - 1.0;
            float a = side_ * (0.30 + 0.16 * sin(0.21 * uSecs + n)) + 0.42 * sin(uSecs * (0.090 + 0.013 * n) + 2.1 * n);
            vec3 way = vec3(sin(a), -0.35, cos(a));
            vec2 from = on_picture(ROOFS[i]), to = on_picture(ROOFS[i] + way * 120.0);
            from.x *= room; to.x *= room;
            vec2 d = normalize(to - from), p = vec2(at.x * room, at.y) - from;
            float along = dot(p, d), off = abs(dot(p, vec2(-d.y, d.x)));
            if (along < 0.0) continue;
            float wide = 0.0055 + 0.030 * along;
            float dust = 0.7 + 0.6 * block(vec3(at * 0.6 + 0.01 * uSecs, 0.2 * n)).b;
            vec3 hue = i == 1 || i == 4 ? vec3(0.42, 0.95, 0.72) : i == 2 ? vec3(0.95, 0.55, 0.92) : vec3(0.55, 0.74, 1.0);
            sum += hue * exp(-off * off / wide / wide * 1.6) * exp(-along * 1.55) * smoothstep(0.0, 0.02, along) * 0.20 * dust * (0.006 / wide + 0.55);
        }
    }
    oColor = vec4(min(sum, vec3(1.0)), 1.0);
}
