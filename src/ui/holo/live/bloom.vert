// Flowers and seed heads, strewn in drifts and never evenly.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what part, how far out on it, how far up, its shade
uniform mat4 uSee;
uniform vec4 uSquares[60];
uniform int uEach;
uniform float uSide;
uniform vec2 uFrom;      // from where to where they stand
uniform int uKind;       // see wildflowers.rs
uniform float uPixel;
uniform vec4 uPlaced[16];  // those that butterflies go to: where, and which way
uniform int uIsPlaced;
out vec3 vColor;

const int DAISY = 0, BUTTERCUP = 1, POPPY = 2, CORNFLOWER = 3, CLOVER = 4, PARSLEY = 5, SAGE = 6, SEEDS = 7, SPIKE = 8, ROSETTE = 9;

// A petal at its foot, at its edge, and the heart of the flower.
void petals(out vec3 foot, out vec3 edge, out vec3 heart) {
    if (uKind == DAISY) { foot = vec3(0.74, 0.75, 0.66); edge = vec3(0.90, 0.90, 0.88); heart = vec3(0.86, 0.50, 0.02); }
    else if (uKind == BUTTERCUP) { foot = vec3(0.80, 0.46, 0.005); edge = vec3(0.96, 0.72, 0.01); heart = vec3(0.62, 0.50, 0.03); }
    else if (uKind == POPPY) { foot = vec3(0.10, 0.004, 0.006); edge = vec3(0.70, 0.020, 0.008); heart = vec3(0.030, 0.036, 0.022); }
    else if (uKind == CORNFLOWER) { foot = vec3(0.20, 0.06, 0.50); edge = vec3(0.075, 0.16, 0.86); heart = vec3(0.12, 0.03, 0.26); }
    else if (uKind == CLOVER) { foot = vec3(0.46, 0.20, 0.30); edge = vec3(0.50, 0.090, 0.29); heart = foot; }
    else if (uKind == PARSLEY) { foot = vec3(0.66, 0.70, 0.52); edge = vec3(0.86, 0.87, 0.80); heart = foot; }
    else { foot = vec3(0.13, 0.035, 0.36); edge = vec3(0.27, 0.095, 0.72); heart = foot; }
}

void main() {
    int s = gl_InstanceID / uEach;
    vec4 two = uSquares[s / 2];
    vec2 square = (s % 2 == 0) ? two.xy : two.zw;
    vec2 one = square + vec2(gl_InstanceID % uEach, float(uKind) * 13.0) * 0.137;
    vec4 a = vec4(hash(one + 0.31), hash(one * 1.7 + 5.2), hash(one + 9.7), hash(one * 1.3 + 2.9));
    vec2 foot = (square + a.xy) * uSide;
    if (uIsPlaced > 0) {
        vec4 placed = uPlaced[gl_InstanceID];
        foot = placed.xy;
        a = vec4(placed.z, placed.w, 0.0, 0.5);
    }
    vec3 root = vec3(foot, ground(foot));
    vec3 off = root - uEye;
    float far = length(off.xy);
    vec4 d = drifts(foot);
    float much = uKind == DAISY ? d.x : uKind == BUTTERCUP ? d.y : uKind == POPPY ? 0.85 * d.z : uKind == CORNFLOWER ? 0.8 * d.w * (1.0 - 0.5 * d.x)
               : uKind == CLOVER ? 0.45 * (1.0 - rank(foot)) * (0.25 + d.w) : uKind == PARSLEY ? 0.9 * rank(foot) * (1.0 - d.z) : uKind == SAGE ? 0.9 * d.w
               : uKind == ROSETTE ? 0.4 : 0.12 + 0.75 * rank(foot);
    // A few stray far from the others.
    much = max(much, uKind < SEEDS ? 0.060 : 0.0);
    float here = step(a.z, much) * step(far, uFrom.y * (0.86 + 0.14 * a.w)) * step(uFrom.x * (1.0 + 0.10 * a.w), far + 0.001);
    vec2 on = abs((foot - uField.xy) / uField.z - 0.5);
    here *= step(max(on.x, on.y), 0.47);
    if (here < 0.5 && uIsPlaced == 0) {
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
        vColor = vec3(0.0);
        return;
    }

    int part = int(aTint.x + 0.5);
    float size = 0.80 + 0.56 * a.w;
    float turn = TAU * a.y * 7.0;
    mat2 round_ = mat2(cos(turn), sin(turn), -sin(turn), cos(turn));
    vec3 p = aPos3 * size;
    // Kept as large as a pixel or so, or they glitter as the wind moves them.
    float thin = part == 0 ? 190.0 : 17.0;
    p.xy *= part == 0 ? 1.0 : max(1.0, thin * uPixel * far);
    p.xy = round_ * p.xy;
    float t = aTint.z;
    // The heads turn to the sun a little, each as it likes.
    if (part == 1 || part == 2) p.z -= dot(p.xy, vec2(0.25, 0.10) + 1.7 * (a.xy - vec2(0.5, 0.32))) * 0.62 * (uKind <= CORNFLOWER ? 1.0 : 0.0);
    float blown = gust(foot);
    float swing = 0.04 + 0.13 * blown + 0.022 * sin(uSecs * (2.2 + a.x) + 6.0 * a.y);
    vec2 leans = uIsPlaced > 0 ? vec2(0.0) : 0.16 * (a.xw - 0.5);
    p.xy += (vec2(0.93, 0.36) * swing + leans) * t * t * (0.4 + aPos3.z);
    vec3 n = normalize(vec3(round_ * aNormal.xy, aNormal.z));

    vec3 inner, edge, heart, base;
    petals(inner, edge, heart);
    float through = 0.0;
    if (part == 1) {
        float at = uKind == POPPY ? smoothstep(0.16, 0.30, aTint.y) : uKind == CLOVER ? smoothstep(0.1, 0.6, aTint.y) : aTint.y;
        base = mix(inner, edge, at) * (0.80 + 0.30 * aTint.w) * (0.88 + 0.2 * a.x);
        through = uKind == CLOVER ? 0.25 : 0.75;
    } else if (part == 2) {
        base = heart * (1.0 - 0.45 * aTint.y);
    } else if (part == 3) {
        base = mix(vec3(0.36, 0.27, 0.12), vec3(0.27, 0.17, 0.16), step(0.5, a.x)) * (0.8 + 0.5 * aTint.w);
        through = 0.55;
    } else {
        base = green(foot) * vec3(0.92, 1.05, 1.25) * (0.7 + 0.6 * aTint.w);
        if (uKind >= SEEDS && uKind != ROSETTE) base = mix(base, vec3(0.32, 0.27, 0.11), 0.75 * t);
        through = 0.45;
    }
    float open = sunny(foot) * cloudless(foot) * (far < 9.0 ? past_flies(root + p) : 1.0);
    float toward = pow(max(dot(normalize(off), uSun), 0.0), 2.0);
    float facing = dot(n, uSun);
    // Low in the grass there is little light.
    float deep = mix(uKind == ROSETTE ? 0.50 : 0.22, 1.0, smoothstep(0.02, 0.24, aPos3.z * size));
    vec3 light = SUNLIGHT * open * (0.22 + 0.66 * max(facing, 0.0) + through * (0.35 * max(-facing, 0.0) + 0.40 * toward)) + SKYLIGHT * (0.62 + 0.25 * n.z);
    vColor = shown(airy(base * light * deep, off));
    gl_Position = uSee * vec4(root + p, 1.0);
}
