// Flowers, strewn in drifts and never evenly.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform vec4 uSquares[60];
uniform int uEach;
uniform float uSide;
uniform float uKind;     // 0 daisies, 1 buttercups
uniform float uPixel;
out vec3 vColor;

void main() {
    int s = gl_InstanceID / uEach;
    vec4 two = uSquares[s / 2];
    vec2 square = (s % 2 == 0) ? two.xy : two.zw;
    vec2 one = square + vec2(gl_InstanceID % uEach, uKind * 13.0) * 0.137;
    vec4 a = vec4(hash(one + 0.31), hash(one * 1.7 + 5.2), hash(one + 9.7), hash(one * 1.3 + 2.9));
    vec2 foot = (square + a.xy) * uSide;
    vec3 root = vec3(foot, ground(foot));
    vec3 off = root - uEye;
    float far = length(off.xy);
    float drift = textureLod(uBlock, vec3(foot / 31.0, 0.15 + 0.4 * uKind), 0.0).b;
    float here = step(0.48 + 0.34 * a.z, drift) * smoothstep(40.0, 26.0, far);

    float size = 0.75 + 0.55 * a.w;
    float turn = TAU * a.z;
    mat2 round_ = mat2(cos(turn), sin(turn), -sin(turn), cos(turn));
    vec3 p = aPos3 * size;
    // Kept as large as a pixel or so, or they glitter as the eye moves.
    p.xy *= max(1.0, 26.0 * uPixel * far);
    float t = clamp(aPos3.z / 0.24, 0.0, 1.0);
    p.xy = round_ * p.xy;
    // The heads turn to the sun a little.
    p.z -= dot(p.xy, uSun.xy) * 0.45 * step(0.5, aTint.x);
    p.z *= 1.18;
    float blown = gust(foot);
    p.xy += vec2(0.93, 0.36) * t * t * (0.03 + 0.09 * blown + 0.02 * sin(uSecs * (2.6 + a.x) + 6.0 * a.y));
    vec3 n = normalize(vec3(round_ * aNormal.xy, aNormal.z));

    vec3 base = vec3(0.07, 0.17, 0.02);
    if (aTint.x > 1.5) base = mix(vec3(0.85, 0.42, 0.01), vec3(0.55, 0.22, 0.01), aTint.y);
    else if (aTint.x > 0.5) base = uKind < 0.5 ? vec3(0.82, 0.82, 0.78) : vec3(0.90, 0.60, 0.015);
    float open = sunny(foot) * cloudless(foot);
    vec3 light = SUNLIGHT * open * (0.30 + 0.70 * abs(dot(n, uSun))) * 0.62 + SKYLIGHT * 0.75;
    vColor = shown(airy(base * light, off));
    gl_Position = here < 0.4 ? vec4(0.0, 0.0, 2.0, 1.0) : uSee * vec4(root + p, 1.0);
}
