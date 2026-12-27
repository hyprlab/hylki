// What grows on the beach and lies there, in the last of the sun.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // what it is, how far across, which, how far along
in vec3 vOwn;            // its plant's number, and how far out and up it is on that
out vec4 oColor;

void main() {
    if (vAt.z < -0.05) discard;
    int kind = int(vTint.x + 0.002);
    float v = vTint.y, side_ = abs(v), which = vTint.z, t = vTint.w, more = fract(vTint.x + 0.002) / 0.9;
    vec3 off = vAt - uEye;
    float far = length(off), near = smoothstep(60.0, 20.0, far);
    vec3 dir = off / far, n = normalize(vFaces);
    bool below = dot(n, dir) > 0.0;
    if (below) n = -n;
    float own = fract(which * 7.3 + vOwn.x * 0.37), other = fract(which * 23.7 + vOwn.x * 1.71);
    float fine = texture(uBlock, vAt / vec3(1.7, 1.7, 0.9)).g, finest = texture(uBlock, vAt * 2.9).g;
    float sun = dot(n, uSun), toward = max(dot(dir, uSun), 0.0);
    bool leaf = kind == SHRUB || kind == PALM || kind == FAN || kind == GRASS || kind == CREEPER || kind == PETAL || kind == THICKET;
    vec3 light;
    if (leaf) {
        vec3 dark = vec3(0.022, 0.066, 0.014), pale = vec3(0.085, 0.165, 0.030);
        float gloss = 0.05, thin = 1.0, deep = 1.0;
        if (kind == PALM) { dark = vec3(0.030, 0.082, 0.014); pale = vec3(0.120, 0.185, 0.028); gloss = 0.085; deep = 0.42 + 0.58 * smoothstep(0.04, 0.42, t); }
        else if (kind == SHRUB) { dark = vec3(0.020, 0.070, 0.022); pale = vec3(0.090, 0.170, 0.040); deep = 0.35 + 0.65 * smoothstep(0.25, 0.95, length(vOwn.yz)); thin = 0.65; }
        else if (kind == THICKET) { dark = vec3(0.018, 0.056, 0.014); pale = vec3(0.080, 0.150, 0.026); deep = 0.16 + 0.84 * more * more; gloss = 0.035; }
        else if (kind == GRASS) { dark = vec3(0.060, 0.092, 0.026); pale = vec3(0.225, 0.215, 0.075); deep = 0.45 + 0.55 * t; }
        else if (kind == CREEPER) { dark = vec3(0.040, 0.105, 0.022); pale = vec3(0.120, 0.215, 0.045); thin = 0.6; }
        vec3 base = mix(dark, pale, clamp(own * 0.75 + 0.6 * (fine - 0.42), 0.0, 1.0));
        base *= mix(vec3(0.86, 0.94, 1.18), vec3(1.22, 1.03, 0.76), fract(vOwn.x * 0.619));
        float rib = smoothstep(0.12 + fwidth(v), 0.02, side_);
        if (kind == PALM) {
            // The rib is pale, the tips are dry, and old leaves go yellow.
            base = mix(base, vec3(0.23, 0.24, 0.075), 0.45 * rib * near);
            float age = smoothstep(0.72, 0.95, own);
            base = mix(base, vec3(0.235, 0.180, 0.040), age * (0.35 + 0.5 * more));
            base = mix(base, vec3(0.20, 0.125, 0.055), smoothstep(0.80, 1.0, more + 0.25 * (other - 0.5)) * 0.8);
            if (which > 0.99) base = mix(vec3(0.115, 0.066, 0.030), vec3(0.32, 0.205, 0.100), fine);
        } else if (kind == PETAL) {
            vec3 hue = fract(vOwn.x * 0.31) < 0.55 ? vec3(0.62, 0.045, 0.075) : vec3(0.72, 0.30, 0.09);
            // On the sand it is the morning glory's.
            if (vOwn.x < 0.5) hue = mix(vec3(0.74, 0.62, 0.74), vec3(0.50, 0.16, 0.52), smoothstep(0.1, 0.7, t));
            base = mix(hue * 0.45, hue, smoothstep(0.0, 0.35, t));
            gloss = 0.01;
        } else if (kind == SHRUB || kind == CREEPER) {
            float s = abs(fract((t - 0.30 * side_) * 6.0) - 0.5);
            base = mix(base, pale * 1.5 + 0.02, near * max(rib * 0.8, 0.35 * smoothstep(0.40, 0.5, s)));
            // Sea grapes turn red as they age.
            base = mix(base, vec3(0.26, 0.070, 0.024), 0.75 * smoothstep(0.90, 0.98, other));
        } else if (kind == GRASS) {
            base = mix(base, vec3(0.36, 0.27, 0.13), 0.75 * smoothstep(0.45, 1.0, t + 0.5 * (other - 0.4)));
        }
        // Light falls in from ahead: most of what is seen is the side in the
        // shade, and glows with what comes through.
        float lit = max(sun, 0.0), back = max(-sun, 0.0);
        vec3 glow = base * vec3(1.75, 1.35, 0.42) * thin * back * (0.45 + 0.9 * pow(toward, 3.0));
        light = base * (SUNLIGHT * lit * 0.95 + SKYLIGHT * (0.52 + 0.48 * n.z)) * deep + SUNLIGHT * glow * mix(0.35, 1.0, deep);
        vec3 h = normalize(uSun - dir);
        light += SUNLIGHT * gloss * pow(max(dot(n, h), 0.0), 26.0) * deep;
        // And the wax on top mirrors the sky.
        float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 4.0);
        light += sky(normalize(vec3(n.xy + dir.xy, abs(n.z) + 0.25))) * (gloss * 0.8 + 0.22 * graze) * deep * (below ? 0.35 : 1.0);
    } else {
        vec3 base;
        float grain = 0.6;
        if (kind == BARK) {
            // Rings where leaves have been, and cracks up through them.
            float ring = abs(fract(t * 18.5) - 0.5) * 2.0;
            base = mix(vec3(0.115, 0.090, 0.068), vec3(0.300, 0.245, 0.190), 0.55 * fine + 0.45 * finest);
            base *= mix(1.0, 0.45, near * smoothstep(0.80, 1.0, ring));
            float around_ = atan(vFaces.y, vFaces.x);
            base *= 1.0 - 0.45 * near * smoothstep(0.62, 0.80, texture(uBlock, vec3(around_ * 0.9, t * 2.2, vOwn.x)).a);
            float grown = smoothstep(0.58, 0.70, texture(uBlock, vAt / 1.1 + 0.3).b + 0.12 * (1.0 - t));
            base = mix(base, vec3(0.175, 0.185, 0.120), grown * 0.6);
        } else if (kind == NUT) {
            base = mix(vec3(0.130, 0.165, 0.030), vec3(0.330, 0.225, 0.120), smoothstep(0.35, 0.75, which + 0.4 * (fine - 0.45)));
            // Fibers along the husk.
            base *= 0.70 + 0.60 * texture(uBlock, vec3(vAt.xy * 5.0, vAt.z * 1.2)).g;
            grain = 0.45;
        } else if (kind == DRIFT) {
            // Gray where the sun got at it, with the grain of the wood.
            float along = texture(uBlock, vec3(vAt.xy * 0.9, vAt.z * 7.0)).g;
            base = mix(vec3(0.145, 0.115, 0.095), vec3(0.42, 0.375, 0.335), along);
        } else {
            base = mix(vec3(0.060, 0.095, 0.022), vec3(0.200, 0.200, 0.055), own);
            base = mix(base, vec3(0.115, 0.080, 0.050), smoothstep(0.70, 0.74, which) * float(vOwn.z < 6.0));
            if (which > 0.99) base = vec3(0.235, 0.150, 0.075);
        }
        n = normalize(n + grain * near * (texture(uBlock, vAt * 3.1).gar + 0.5 * texture(uBlock, vAt * 8.0).gar - 0.67));
        sun = dot(n, uSun);
        light = base * (SUNLIGHT * max(sun, 0.0) * 1.05 + SKYLIGHT * (0.55 + 0.45 * n.z));
        // The last light runs round its edge.
        light += SUNLIGHT * base * 0.8 * pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 3.0) * toward;
    }
    if (leaf) light *= mix(vec3(1.0), vec3(0.20, 0.20, 0.22), crowns(far));
    else light *= 1.0 - 0.5 * crowns(far);
    oColor = vec4(shown(airy(light, off, 5200.0)), 1.0);
}
