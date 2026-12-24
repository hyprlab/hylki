// Outside the glass: a tunnel of drawn out stars, gold ahead and blue where
// it goes by, with veils of light between.
vec3 rush(vec3 dir) {
    // It all comes from a point ahead, a little to the right and up.
    vec3 to = normalize(vec3(0.10, 1.0, 0.30));
    vec3 side_ = normalize(cross(to, vec3(0.0, 0.0, 1.0))), up = cross(side_, to);
    float ahead = dot(dir, to), r = length(vec2(dot(dir, side_), dot(dir, up)));
    float a = atan(dot(dir, up), dot(dir, side_)) / TAU + 0.5;
    float depth = ahead / max(r, 0.004);
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float n = float(i), many = 46.0 + 38.0 * n;
        float on = a * many + 7.3 * n, lane = mod(floor(on), many);
        vec2 h = hash2(vec2(lane, n * 5.0));
        float speed = 0.85 + 0.9 * h.x;
        float z = depth * (0.30 + 0.05 * n) + uSecs * speed + 13.0 * h.y;
        float pass = fract(z / 6.0), which = floor(z / 6.0);
        float there = step(0.60, hash(vec2(lane + 0.5, which + 11.0 * n)));
        float off = abs(fract(on) - 0.5 - 0.5 * (h.y - 0.5));
        float wide = (0.030 + 0.05 * h.x) * (1.0 + 0.8 * r);
        float streak = exp(-pow(off / wide, 2.0)) * smoothstep(0.0, 0.05, pass) * exp(-pass * (3.2 + 2.0 * h.x));
        vec3 hue = mix(vec3(0.42, 0.72, 1.35), vec3(1.25, 0.86, 0.45), step(0.74, h.y));
        hue = mix(hue, vec3(1.1, 1.05, 1.0), smoothstep(0.35, 0.05, r) * 0.6);
        sum += hue * streak * there * smoothstep(0.015, 0.20, r) * (1.5 + 1.6 * r);
    }
    // Veils that turn slowly round the way ahead.
    float veil = block(vec3(cos(a * TAU) * 0.35 + 0.05 * depth, sin(a * TAU) * 0.35 + 0.012 * uSecs, 0.045 * depth + 0.050 * uSecs)).b;
    float thin = block(vec3(cos(a * TAU) * 0.9, sin(a * TAU) * 0.9, 0.10 * depth + 0.09 * uSecs)).b;
    vec3 deep = mix(vec3(0.006, 0.013, 0.040), vec3(0.030, 0.100, 0.205), smoothstep(0.35, 0.85, veil));
    deep += vec3(0.150, 0.045, 0.190) * smoothstep(0.52, 0.88, thin) * 0.75;
    deep += vec3(0.95, 0.70, 0.42) * (0.42 * exp(-r * 9.0) + 1.1 * exp(-r * 42.0));
    return deep + sum;
}

void main() {
    vec2 at = on_plate();
    vec3 dir = normalize(vDir);
    vec4 lamps = texture(uPlateA, at), stars = texture(uPlateB, at);
    float pass = 0.72 + 0.55 * block(vec3(uSecs * 0.13, 0.3, 0.2)).b;
    vec3 light = lamps.rgb + stars.rgb * pass;
    float open = stars.a;
    if (open > 0.002) {
        light += rush(dir) * open;
        // The lamps, faint in the glass.
        vec3 p = uEye + dir * 7.0;
        light += vec3(0.030, 0.017, 0.008) * exp(-abs(p.z - 2.0) * 0.8) * open;
    }
    // The deck and the tables are polished: the stars run through them too.
    if (dir.z < -0.02 && open < 0.5) {
        float t = uEye.z / -dir.z;
        vec2 q = uEye.xy + dir.xy * t;
        if (abs(t - lamps.a) < 0.05 && length(q - vec2(0.0, 3.4)) > 3.17) {
            float graze = 0.05 + 0.5 * pow(1.0 + dir.z, 5.0);
            light += rush(vec3(dir.xy, -dir.z)) * graze * smoothstep(0.02, 0.5, stars.b * 6.0);
        }
    }
    oColor = vec4(shown(light), 1.0);
}
