// The clouds were looked at in steps that start elsewhere in each of the
// sixteen pixels of a square. All sixteen together are even.
in vec2 vUv;
out vec4 oColor;

uniform highp sampler2D uGas;

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy), last = textureSize(uGas, 0) - 1;
    vec4 sum = vec4(0.0);
    for (int i = 0; i < 16; i++) {
        sum += texelFetch(uGas, clamp(at + ivec2(i % 4, i / 4) - 2, ivec2(0), last), 0);
    }
    oColor = sum / 16.0;
}
