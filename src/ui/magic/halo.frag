// The light a sheet's line throws round it, in the account's color: faint at
// rest, wide and bright under the pointer.
in vec2 vAt;
in vec3 vNormal;
out vec4 oColor;

uniform vec4 uRect;
uniform vec3 uHue;
uniform float uRadius;
uniform float uGlow;
uniform float uAlpha;

float outline(vec2 at, vec2 size, float r) {
    vec2 q = abs(at - 0.5 * size) - 0.5 * size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    float d = max(outline(vAt, uRect.zw, uRadius), 0.0);
    float close = exp(-d / mix(4.0, 7.0, uGlow));
    float wide = exp(-d / mix(13.0, 24.0, uGlow));
    float a = (close * mix(0.30, 0.62, uGlow) + wide * mix(0.11, 0.44, uGlow)) * uAlpha;
    // Nothing is left of it at the edge of what is drawn.
    a *= 1.0 - smoothstep(60.0, 90.0, d);
    // A tint rather than light alone, which bleached the sheet behind.
    oColor = vec4(uHue * a, min(a * 0.85, 1.0));
}
