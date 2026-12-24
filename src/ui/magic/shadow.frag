// The soft shadow a sheet throws on what is behind it.
in vec2 vAt;
in vec3 vNormal;
out vec4 oColor;

uniform vec4 uRect;
uniform float uSoft;
uniform float uAlpha;
uniform float uLifted;   // the foot of the page stands off the ground

float outline(vec2 at, vec2 size, float r) {
    vec2 q = abs(at - 0.5 * size) - 0.5 * size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    vec2 size = uRect.zw;
    float side = abs(vAt.x / size.x - 0.5) * 2.0;
    float foot = smoothstep(0.72, 1.0, vAt.y / size.y) * smoothstep(0.35, 1.0, side);
    float d = outline(vAt, size, uSoft * 0.5) - uLifted * foot * uSoft * 0.35;
    float a = 1.0 - smoothstep(-uSoft, uSoft, d);
    a = a * a * uAlpha;
    oColor = vec4(0.0, 0.0, 0.0, a);
}
