// A butterfly, for what draws it and for its shadow: flutter.rs says how it
// is held. Its wings give way as they beat: their tips come after.
uniform vec4 uHeldIs[3];
uniform vec4 uHeldWas[3];
uniform vec4 uWingsIs[3];    // how far up they are, then how it sits, and on what
uniform vec4 uWingsWas[3];

// Where a point `p` of `part` is, with the way `n` it faces.
vec3 winged(vec3 p, float part, vec4 rows[3], vec4 wings[3], out vec3 n) {
    n = vec3(0.0, 0.0, 1.0);
    if (part < 1.5) {
        float side = p.x < 0.0 ? -1.0 : 1.0;
        vec3 q = vec3(abs(p.x), p.yz);
        if (part < 0.5) {
            // Drawn back about its root.
            float c = cos(wings[1].x), s = sin(wings[1].x);
            vec2 off = q.xy - vec2(0.035, 0.045);
            q.xy = vec2(0.035, 0.045) + vec2(c * off.x + s * off.y, c * off.y - s * off.x);
        }
        float out_ = max(q.x - 0.030, 0.0);
        float up = mix(part < 0.5 ? wings[0].x : wings[0].z, part < 0.5 ? wings[0].y : wings[0].w, min(out_ * out_ * 1.3, 1.0));
        float c = cos(up), s = sin(up);
        p = vec3(side * (0.030 + out_ * c - q.z * s), q.y, out_ * s + q.z * c);
        n = vec3(-side * s, 0.0, c);
    }
    n = normalize(vec3(dot(rows[0].xyz, n), dot(rows[1].xyz, n), dot(rows[2].xyz, n)));
    vec4 at = vec4(p, 1.0);
    return vec3(dot(rows[0], at), dot(rows[1], at), dot(rows[2], at));
}

// And its body, that no wing carries.
vec3 bodily(vec3 n, vec4 rows[3]) {
    return normalize(vec3(dot(rows[0].xyz, n), dot(rows[1].xyz, n), dot(rows[2].xyz, n)));
}
