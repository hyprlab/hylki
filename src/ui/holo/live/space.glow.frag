// The beams laid over the picture.
in vec3 vDir;
in vec2 vUv;
out vec4 oColor;

uniform highp sampler2D uBeams;

void main() {
    vec3 c = textureLod(uBeams, vUv, 0.0).rgb;
    oColor = vec4(c * 0.42 + (dither(gl_FragCoord.xy) - 0.5) / 255.0, 0.0);
}
