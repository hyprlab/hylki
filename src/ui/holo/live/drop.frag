// How much water a drop puts at a place. What several put there is added up,
// so that they flow together where they touch.
in vec2 vIn;
in float vSize;
in float vOwn;
in vec4 vHow;
in vec2 vUp;
out vec4 oColor;

void main() {
    vec2 q = vIn;
    // No rim is round: it catches on whatever is on the glass. The larger the
    // drop the more it does.
    float much = 0.11 * smoothstep(0.0025, 0.0100, vSize) * (1.0 - 0.7 * vHow.z);
    q += much * vec2(sin(1.7 * q.y + 2.1 * vOwn) + 0.6 * sin(3.1 * q.y - 1.3 * vOwn), sin(1.9 * q.x + 3.3 * vOwn) + 0.5 * sin(2.7 * q.x + 0.7 * vOwn));
    // It hangs: heavy below, and drawn to a tail above.
    q = vec2(dot(q, vec2(vUp.y, -vUp.x)), dot(q, vUp));
    q.x /= 1.0 + vHow.z * (0.10 - 0.42 * smoothstep(-0.4, 1.7, q.y));
    q.y /= 1.0 + 0.55 * vHow.z * smoothstep(-0.7, 0.9, q.y);
    q = q.x * vec2(vUp.y, -vUp.x) + q.y * vUp;
    // And is drawn out along some way.
    float long_ = length(vHow.xy);
    vec2 way = long_ > 1e-3 ? vHow.xy / long_ : vec2(0.0, 1.0);
    vec2 p = vec2(dot(q, way) / (1.0 + long_), dot(q, vec2(-way.y, way.x)) * sqrt(1.0 + long_));
    float w = max(1.0 - dot(p, p) / 1.9, 0.0);
    w *= w * vHow.w;
    oColor = vec4(w, w * vSize, 0.0, 0.0);
}
