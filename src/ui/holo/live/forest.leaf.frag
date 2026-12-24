// Leaves, stalks, bark and stones, all of it wet.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vOwn;
uniform float uDown;

void main() {
    if (uDown < 0.0 && vAt.z < 0.0) discard;
    float kind = floor(vTint.x + 0.5), v = vTint.y, t = vTint.w, own = fract(vTint.z * 7.3 + vOwn.x * 0.37);
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far, n = normalize(vFaces);
    bool leaf = kind > 0.5 && kind < 5.5 || kind == 7.0;
    float side_ = abs(v);
    if (kind == 3.0) {
        // Slits from the edge toward the rib, and holes between them.
        float s = (t - 0.30 * side_) * 6.5 + 0.35 * own, cell = fract(s) - 0.5;
        float deep = smoothstep(0.30, 0.62, side_);
        if (abs(cell) < 0.17 * deep && t > 0.10 && t < 0.93) discard;
        vec2 hole = vec2((fract(s + 0.5) - 0.5) * 1.2, (side_ - 0.24) * 2.6);
        if (length(hole) < 0.17 && t > 0.2 && t < 0.8) discard;
    } else if (kind == 2.0) {
        // Torn by the wind, here and there.
        float s = (t + 0.10 * side_) * 21.0 + sign(v) * 5.0, cell = floor(s);
        if (hash(vec2(cell, own * 50.0)) > 0.66 && abs(fract(s) - 0.5) < 0.055 * smoothstep(0.12, 0.9, side_)) discard;
    }
    bool below = dot(vFaces, dir) > 0.0;
    float up = n.z;
    if (below) n = -n;
    float open = open_at(vAt), sun = sun_at(vAt + vec3(0.0, 0.0, 0.03));
    float fine = block(vAt * 1.7).g;
    vec3 light;
    float gloss = 0.05, film = 0.0;
    if (leaf) {
        vec3 dark, pale;
        if (kind == 1.0) { dark = vec3(0.012, 0.105, 0.030); pale = vec3(0.060, 0.265, 0.045); }
        else if (kind == 2.0) { dark = vec3(0.040, 0.180, 0.022); pale = vec3(0.150, 0.390, 0.040); }
        else if (kind == 3.0) { dark = vec3(0.008, 0.082, 0.034); pale = vec3(0.032, 0.190, 0.050); }
        else if (kind == 4.0) { dark = vec3(0.030, 0.150, 0.020); pale = vec3(0.110, 0.330, 0.035); }
        else if (kind == 7.0) { dark = vec3(0.560, 0.025, 0.045); pale = vec3(0.900, 0.130, 0.060); }
        else { dark = vec3(0.012, 0.085, 0.026); pale = vec3(0.050, 0.210, 0.040); }
        vec3 base = mix(dark, pale, clamp(own * 0.85 + 0.35 * (fine - 0.5), 0.0, 1.0));
        float vein = 0.0;
        if (kind < 3.5) {
            // A pale rib, and veins that leave it on both sides.
            float many = kind == 2.0 ? 46.0 : 9.0, lean = kind == 2.0 ? 0.05 : 0.33;
            float s = abs(fract((t - lean * side_) * many) - 0.5), pixel = fwidth((t - lean * side_) * many);
            float rib = smoothstep(0.035 + fwidth(v), 0.012, side_) * smoothstep(1.0, 0.8, t);
            vein = smoothstep(0.07 + pixel, 0.0, s) * clamp(0.14 / pixel, 0.0, 1.0) * (kind == 2.0 ? 0.35 : 0.6);
            n = normalize(n + (kind == 2.0 ? 0.10 : 0.22) * (smoothstep(0.0, 0.5, s) - 0.5) * vec3(cos(own * 9.0), sin(own * 9.0), 0.0));
            base = mix(base, pale * 1.5 + 0.04, max(rib, vein * 0.7));
            vein = max(vein, rib);
        }
        // Water stands on it in beads, and some of it runs to the tip.
        vec2 q = vec2(v * 7.0, t * 13.0) + own * 40.0, cell = floor(q);
        vec2 h = hash2(cell), d = fract(q) - 0.25 - 0.5 * h;
        float near = smoothstep(9.0, 2.5, far) * step(kind, 3.5);
        float bead = smoothstep(0.17 * h.x + 0.05, 0.0, length(d)) * step(0.42, h.y) * near;
        n = normalize(n - bead * 2.6 * vec3(d, 0.0));
        float run = smoothstep(0.55, 0.95, block(vec3(v * 1.6 + own * 3.0, t * 0.35 - uSecs * 0.045, own)).a);
        film = 0.55 + 0.45 * run;
        float lit = sun * open;
        light = base * SKYLIGHT * (lit * (0.26 + 0.74 * max(n.z, 0.0)) + 0.060 * open + 0.012);
        // From beneath a leaf glows with the light on its other side.
        if (below) light += base * vec3(1.9, 1.55, 0.35) * lit * abs(up) * 0.95 * (1.0 - 0.45 * vein);
        gloss = kind == 4.0 || kind == 5.0 ? 0.035 : 0.055;
        light *= 1.0 + 0.5 * bead;
    } else {
        vec3 base;
        if (kind == 0.0) {
            float crack = block(vec3(vTint.y * 2.0, vAt.z * 0.32, vOwn.x)).g;
            base = mix(vec3(0.030, 0.024, 0.018), vec3(0.150, 0.120, 0.088), crack);
            float moss = smoothstep(0.36, 0.70, block(vAt * 0.55 + vOwn.x).b + 0.30 * n.z + 0.22 * exp(-vAt.z * 0.5) - 0.10);
            base = mix(base, mix(vec3(0.030, 0.085, 0.014), vec3(0.120, 0.230, 0.030), fine), moss * 0.88);
            gloss = 0.045 * (1.0 - moss * 0.7);
        } else if (kind == 8.0) {
            float moss = smoothstep(0.35, 0.75, n.z + 0.5 * (fine - 0.5));
            base = mix(vec3(0.040, 0.044, 0.044) * (0.6 + 0.9 * fine), mix(vec3(0.035, 0.095, 0.014), vec3(0.120, 0.240, 0.030), fine), moss * smoothstep(0.02, 0.16, vAt.z));
            gloss = 0.07 * (1.0 - 0.7 * moss);
        } else {
            base = mix(vec3(0.045, 0.130, 0.025), vec3(0.110, 0.200, 0.040), own);
        }
        n = normalize(n + 0.5 * (block(vAt * 2.1).gag - 0.45));
        film = 0.8;
        light = base * SKYLIGHT * (sun * open * (0.42 + 0.58 * max(n.z, 0.0)) + 0.11 * open + 0.03);
    }
    float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 5.0);
    vec3 way = reflect(dir, n);
    light += around(way, open) * (gloss + 0.55 * graze) * film * (0.25 + 0.75 * sun);
    // Where the water stands thickest it glistens.
    float glint = pow(max(dot(way, normalize(vec3(0.06, 0.40, 0.90))), 0.0), 260.0) + 0.7 * pow(max(dot(way, normalize(vec3(-0.35, 0.05, 0.93))), 0.0), 420.0);
    light += vec3(1.0, 1.15, 1.05) * glint * film * (0.20 + 1.10 * sun) * open * (leaf ? 0.75 : 0.35);
    oColor = vec4(shown(airy(light * 1.08, off)), 1.0);
}
