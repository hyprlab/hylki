// What the sand, the reef and the water have in common.
uniform highp sampler2D uBed;
uniform vec3 uField;     // where the table of the bed begins, and how far it goes

// How high the bed lies; far out it only falls.
float bed(vec2 p) {
    vec2 at = (p - uField.xy) / uField.z;
    float z = textureLod(uBed, at, 0.0).r;
    vec2 out_ = max(max(-at, at - 1.0), 0.0) * uField.z;
    return z - 0.02 * max(out_.x, out_.y);
}

// How high the water stands along the shore: it runs up and draws back, not
// everywhere at once.
float swash(vec2 p) {
    return 0.055 * sin(0.62 * uSecs - 0.045 * p.y) + 0.022 * sin(1.07 * uSecs + 0.12 * p.y);
}

vec3 airy(vec3 light, vec3 off, float clear) {
    float far = length(off);
    vec3 dir = off / far;
    vec3 haze = mix(vec3(0.60, 0.30, 0.42), sky(normalize(vec3(dir.xy, 0.05))), 0.12 + 0.88 * pow(max(dot(dir, uSun), 0.0), 9.0)) * 0.80;
    return mix(haze, light, exp(-far / clear));
}
