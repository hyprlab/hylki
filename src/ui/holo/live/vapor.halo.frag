// The light round the ring that hangs in the air.
in vec3 vAt;

void main() {
    vec2 q = vAt.xz - RING.xz;
    float off = abs(length(q) - ROUND);
    float in_ = smoothstep(2.6, 1.0, off);
    vec3 c = vec3(0.04, 0.46, 0.60) * (exp(-off * 7.0) * 0.75 + exp(-off * 2.2) * 0.22) * uRingOn * in_;
    oColor = vec4(c, 0.0);
}
