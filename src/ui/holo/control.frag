// The arrows laid over the room, with their shadow and the glow of the one
// under the pointer, both read from the arrows' own shape.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform sampler2D uArrows;
uniform vec4 uCrop;      // which arrow
uniform float uAlpha;
uniform vec3 uHue;
uniform float uLevel;

void main() {
    vec4 arrow = texture(uArrows, uCrop.xy + vPart * uCrop.zw);
    // Soft copies of the shape, kept to its own half of the picture.
    vec2 under = clamp(vPart + vec2(0.0, 0.10), 0.02, 0.98);
    vec2 here = clamp(vPart, 0.14, 0.86);
    float shade = textureLod(uArrows, uCrop.xy + under * uCrop.zw, 3.6).a;
    float glow = textureLod(uArrows, uCrop.xy + here * uCrop.zw, 4.6).a;
    vec2 rim = smoothstep(vec2(0.0), vec2(0.14), vPart) * smoothstep(vec2(1.0), vec2(0.86), vPart);
    float edge = rim.x * rim.y;
    vec4 below = vec4(uHue * glow * uLevel * 0.55, 0.62 * shade * (1.0 - 0.6 * uLevel)) * edge;
    vec4 color = arrow + below * (1.0 - arrow.a);
    oColor = color * uAlpha;
}
