// How high the thread stands on the glass, over 0.01 below it. Of several the
// highest counts, so the pieces make one line without a joint.
in vec2 vAt;
flat in vec3 vFrom;
flat in vec3 vTo;
out vec4 oColor;

void main() {
    vec2 way = vTo.xy - vFrom.xy, off = vAt - vFrom.xy;
    float along = clamp(dot(off, way) / max(dot(way, way), 1e-12), 0.0, 1.0);
    float thick = max(mix(vFrom.z, vTo.z, along), 1e-5);
    float p = length(off - along * way) / thick;
    oColor = vec4(0.0, 0.0, max(0.5 * thick * (1.0 - p * p) + 0.01, 0.0), 0.0);
}
