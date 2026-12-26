// From light to a picture, as a camera would take it.
in vec2 vUv;
uniform highp sampler2D uNow;
uniform highp sampler2D uSoft;
uniform highp sampler2D uBeams;
uniform vec2 uSize;
uniform float uTurn;
out vec4 oColor;

// A wide blur from the smaller copies, each read from four places so that
// their points do not show.
vec3 glow(vec2 uv) {
    vec3 sum = vec3(0.0);
    vec2 size = vec2(textureSize(uSoft, 0));
    for (int i = 1; i < 6; i++) {
        float level = float(i);
        vec2 off = exp2(level) * 0.75 / size;
        vec3 c = textureLod(uSoft, uv + off * vec2(1.0, 0.4), level).rgb + textureLod(uSoft, uv + off * vec2(-0.4, 1.0), level).rgb
            + textureLod(uSoft, uv - off * vec2(1.0, 0.4), level).rgb + textureLod(uSoft, uv + off * vec2(0.4, -1.0), level).rgb;
        sum += c * 0.25;
    }
    return sum / 5.0;
}

// The curve of a film: soft at both ends, and what is very bright pales.
vec3 film(vec3 c) {
    c = mat3(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777) * c;
    c = (c * (c + 0.0245786) - 0.000090537) / (c * (0.983729 * c + 0.4329510) + 0.238081);
    c = mat3(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602) * c;
    return clamp(c, 0.0, 1.0);
}

void main() {
    // The edges were smoothed over many pictures, which leaves it a little
    // soft: that is taken back, but never past what is next to it.
    ivec2 at = ivec2(gl_FragCoord.xy), most = textureSize(uNow, 0) - 1;
    vec3 c = texelFetch(uNow, at, 0).rgb, low = c, high = c, sum = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        vec3 b = texelFetch(uNow, clamp(at + ivec2(i < 2 ? 2 * i - 1 : 0, i < 2 ? 0 : 2 * i - 5), ivec2(0), most), 0).rgb;
        low = min(low, b);
        high = max(high, b);
        sum += b;
    }
    c = clamp(c + CRISP * (c - 0.25 * sum), low, high);
    c = mix(c, glow(vUv), 0.075);
    vec2 q = vUv - 0.5;
    c *= 1.0 - 0.38 * dot(q, q);
    // The air or the water has taken color away: some is put back, as one
    // does.
    c = max(mix(vec3(dot(c, vec3(0.25, 0.60, 0.15))), c, VIVID), 0.0);
    c = film(c * BRIGHT);
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.10);
    c = pow(c, vec3(1.0 / 2.2));
    // Grain finer than a step of color, or the water shows in bands.
    float grain = fract(52.9829189 * fract(dot(gl_FragCoord.xy + 5.588 * mod(uTurn, 64.0), vec2(0.06711056, 0.00583715)))) - 0.5;
    oColor = vec4(c + grain / 170.0, 1.0);
}
