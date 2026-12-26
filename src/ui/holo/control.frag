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
uniform float uMore;     // how much larger than its picture this is
uniform vec4 uBent;      // how it leans (cos, sin), and how wide and high it is

void main() {
    // Back to where that is on the one standing straight. It leans and is
    // squashed from its foot.
    const vec2 FOOT = vec2(0.0, -0.36);
    vec2 at = (vPart - 0.5) * uMore - FOOT;
    at = mat2(uBent.x, uBent.y, -uBent.y, uBent.x) * at / uBent.zw;
    vec2 part = at + FOOT + 0.5;
    float on = step(0.0, min(min(part.x, part.y), min(1.0 - part.x, 1.0 - part.y)));
    part = clamp(part, 0.0, 1.0);
    vec4 arrow = texture(uArrows, uCrop.xy + part * uCrop.zw) * on;
    // Soft copies of the shape, kept to its own half of the picture.
    vec2 under = clamp(part + vec2(0.0, 0.10), 0.02, 0.98);
    vec2 here = clamp(part, 0.14, 0.86);
    float shade = textureLod(uArrows, uCrop.xy + under * uCrop.zw, 3.6).a;
    float glow = textureLod(uArrows, uCrop.xy + here * uCrop.zw, 4.6).a;
    vec2 rim = smoothstep(vec2(0.0), vec2(0.14), part) * smoothstep(vec2(1.0), vec2(0.86), part);
    float edge = rim.x * rim.y * on;
    vec4 below = vec4(uHue * glow * uLevel * 0.55, 0.62 * shade * (1.0 - 0.6 * uLevel)) * edge;
    vec4 color = arrow + below * (1.0 - arrow.a);
    oColor = color * uAlpha;
}
