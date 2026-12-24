// How much water a drop puts at a place. What several put there is added up,
// so that they flow together where they touch.
in vec2 vIn;
in float vSize;
in float vLong;
in float vOwn;
out vec4 oColor;

void main() {
    vec2 q = vIn;
    // None is quite round: a little heavier below, and dented.
    q.y /= q.y > 0.0 ? 1.0 + 1.5 * vLong + 0.10 * fract(vOwn * 0.37) : 0.96;
    q.x /= 1.0 - (0.16 + 0.34 * vLong) * smoothstep(-0.5, 1.2, q.y);
    float a = atan(q.y, q.x);
    float dent = 1.0 + smoothstep(0.003, 0.008, vSize) * (0.07 * sin(2.0 * a + vOwn) + 0.045 * sin(3.0 * a + 2.3 * vOwn));
    float d = dot(q, q) / (dent * dent) / 1.9;
    float w = max(1.0 - d, 0.0);
    w *= w;
    oColor = vec4(w, w * vSize, 0.0, 0.0);
}
