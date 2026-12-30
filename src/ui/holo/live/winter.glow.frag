// The light that falls in between the trees, as the frost in the air shows it:
// soft enough for a picture a third as large.
void main() {
    vec3 dir = normalize(vDir);
    float far = far_at();
    // How much of the way is in the sun, which the frost in the air shows. It
    // drifts, and lies thicker in the hollows.
    float way = min(far, 60.0), start = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))), sum = 0.0, was = 0.0;
    if (dir.z < 0.0) way = min(way, -uEye.z / dir.z);
    for (int i = 0; i < 10; i++) {
        float t = (float(i) + start) / 10.0, d = way * t * (0.40 + 0.60 * t), wide = max(d - was, 0.0);
        was = d;
        vec3 p = uEye + dir * d;
        float wisp = 0.40 + 1.2 * smoothstep(0.30, 0.75, block(p * vec3(0.055, 0.055, 0.12) + vec3(0.007, -0.004, 0.002) * uSecs).b);
        sum += lit(p) * wisp * exp(-max(p.z, 0.0) / 14.0) * exp(-pow(d / 44.0, 1.4)) * wide * smoothstep(0.5, 9.0, d);
    }
    oColor = vec4(sqrt(sum / 32.0));
}
