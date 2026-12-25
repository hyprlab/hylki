// The dark, the clouds in it and the star.
in vec3 vDir;
in vec2 vUv;
out vec4 oColor;

uniform highp sampler2D uGas;
uniform vec3 uRight;
uniform vec3 uUp;

void main() {
    vec3 dir = normalize(vDir);
    // The clouds are coarser than the picture, and were looked at in steps
    // that differ from pixel to pixel: both are evened out.
    vec2 texel = 1.0 / vec2(textureSize(uGas, 0));
    vec4 gas_ = vec4(0.0);
    for (int i = 0; i < 16; i++) {
        vec2 at = vec2(float(i % 4), float(i / 4)) - 1.5;
        gas_ += textureLod(uGas, vUv + at * texel, 0.0) / 16.0;
    }
    // Never quite black: what is too far off to be seen one by one.
    float haze = block(dir * 0.55 + 0.2).a * block(dir * 1.7).b;
    vec3 c = mix(vec3(0.0035, 0.0040, 0.0120), gas(side_of(dir)) * 0.030, 0.35) * (0.5 + 1.8 * haze);
    vec3 to = normalize(uStar);
    float off = length(dir - to);
    float open = 1.0 - gas_.a;
    c = c * open + gas_.rgb;
    // The star, with the fine rays an eye sees round any light too bright
    // for it.
    vec2 q = vec2(dot(dir - to, normalize(uRight)), dot(dir - to, normalize(uUp)));
    float round_ = atan(q.y, q.x);
    float rays = pow(abs(cos(round_ * 3.0 + 0.4)), 60.0) + 0.6 * pow(abs(cos(round_ * 5.0 + 1.3 + 0.03 * sin(uSecs * 0.4))), 90.0);
    float star = 16.0 * exp(-pow(off / 0.0085, 3.0)) + 0.00055 / (off * off + 0.00022) + 0.035 * exp(-off * 6.0);
    star += 0.0060 / (off + 0.012) * rays * exp(-off * 16.0);
    c += STARLIGHT * star * (0.30 + 0.70 * open);
    oColor = vec4(shown(c) + (dither(gl_FragCoord.xy) - 0.5) / 255.0, 1.0);
}
