// The dark and the clouds in it.
in vec3 vDir;
in vec2 vUv;
out vec4 oColor;

uniform highp sampler2D uGas;
uniform highp sampler2D uNext;
uniform float uBetween;

void main() {
    vec3 dir = normalize(vDir);
    vec4 gas_ = mix(textureLod(uGas, vUv, 0.0), textureLod(uNext, vUv, 0.0), uBetween);
    // Never quite black: what is too far off to be seen one by one.
    float haze = block(dir * 0.55 + 0.2).a * block(dir * 1.7).b;
    // Several places along the accounts' colors, or one would end in a line.
    float side = side_of(dir);
    vec3 hue = vec3(0.0);
    for (int i = -3; i <= 3; i++) hue += gas(side + 0.07 * float(i)) / 7.0;
    vec3 c = mix(vec3(0.0035, 0.0040, 0.0120), hue * 0.030, 0.35) * (0.5 + 1.8 * haze);
    c = c * (1.0 - gas_.a) + gas_.rgb;
    oColor = vec4(shown(c) + (dither(gl_FragCoord.xy) - 0.5) / 255.0, 1.0);
}
