// Only whether a leaf is there at a point: some are slit, some cut to their
// ribs, and something has eaten of others.
in vec3 vAt;
in vec4 vTint;
in vec3 vOwn;
uniform float uDown;

void main() {
    // The brook does not show its own bed.
    if (uDown < 0.0 && vAt.z < 0.0) discard;
    int kind = int(vTint.x + 0.5);
    float v = vTint.y, t = vTint.w, side_ = abs(v), which = vTint.z;
    float own = fract(which * 7.3 + vOwn.x * 0.37), other = fract(which * 23.7 + vOwn.x * 1.71), far = distance(vAt, uEye);
    bool leaf = kind >= EAR;
    if (kind == SLIT) {
        // Slits from the edge toward the rib, and holes between them.
        float s = (t - 0.32 * side_) * 7.0 + 0.5 * own + 0.12 * sin(t * 19.0 + own * 9.0), cell = fract(s) - 0.5;
        float one = hash(vec2(floor(s), which * 31.0 + sign(v)));
        float deep = smoothstep(0.26 + 0.24 * one, 0.70, side_);
        if (abs(cell) < 0.20 * sqrt(deep) && t > 0.05 && t < 0.92) discard;
        vec2 hole = vec2((fract(s + 0.5) - 0.5) * 1.15, (side_ - 0.21 - 0.05 * one) * 2.9);
        if (length(hole) < 0.10 + 0.09 * one && t > 0.16 && t < 0.80) discard;
    } else if (kind == FERN) {
        // Each leaflet is cut to its rib into lobes of its own.
        float tooth = abs(fract(t * 11.0 - 0.35 * side_ * sign(v)) - 0.5) * 2.0;
        if (side_ > 0.30 + 0.80 * sqrt(1.0 - tooth * tooth) && t < 0.96) discard;
    }
    // Something has eaten of some of the broad ones.
    if (leaf && (kind <= SLIT || kind == STRIPED || kind == GINGER) && other > 0.62 && far < 9.0) {
        vec2 q = vec2(v * 2.6, t * 6.0) + own * 40.0, cell = floor(q);
        vec2 h = hash2(cell + 1.7);
        float d = length((fract(q) - 0.3 - 0.4 * h) * vec2(1.0, 0.8)) + 0.05 * sin(atan(fract(q.y) - 0.5, fract(q.x) - 0.5) * 5.0);
        if (h.x > 0.80 && d < 0.05 + 0.16 * h.y) discard;
    }
    oColor = vec4(1.0);
}
