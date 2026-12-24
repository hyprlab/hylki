// A picture as it is, at whatever size it is wanted.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform highp sampler2D uFrom;

void main() {
    oColor = textureLod(uFrom, vUv, 0.0);
}
