// Everything that swims, each in its own way.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // which part, and three numbers of that part's
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform int uKind;       // as in guests.rs
uniform float uSecs;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
flat out float vOwn;    // a number of its own, 0 to 1
out vec3 vOn;            // the place on it, before it moves

mat2 turn(float a) {
    float s = sin(a), c = cos(a);
    return mat2(c, s, -s, c);
}

void main() {
    ivec2 at = ivec2(uFirst + gl_InstanceID, 0);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    vec3 p = aPos3, n = aNormal;
    float beat = how.y;
    vOn = p;
    if (uKind <= SHARK) {
        // A wave runs down the body and is widest at the tail. The deep ones
        // hold their bodies stiffer.
        bool stiff = uKind >= TANG && uKind <= ANGEL;
        float quick = uKind == SHARK ? 3.2 : 8.5 / (0.6 + how.x), loose = pow(max((stiff ? 0.22 : 0.40) - p.x, 0.0), 1.6);
        float a = 6.0 * p.x + quick * uSecs + beat * 7.0, wide = uKind == SHARK ? 0.16 : 0.20;
        if (aTint.x == OAR) {
            // These row, first one edge and then the other.
            float side = sign(p.y), out_ = aTint.w, b = 0.75 * quick * uSecs + beat * 5.0 + side * 0.4 + aTint.y * 0.16;
            p.y += side * out_ * (0.42 * sin(b) + 0.10);
            p.x += out_ * 0.30 * (1.0 - cos(b));
            p.z += out_ * 0.22 * cos(b + aTint.y * 0.10);
            n = normalize(n + vec3(0.5 * sin(b) * side, 0.0, 0.3 * cos(b)));
        }
        p.y += wide * loose * sin(a);
        // What is thin trails after and ripples.
        if (aTint.x == FIN || aTint.x == TAIL) p.y += 0.020 * aTint.z * aTint.z * sin(a - 1.3 - aTint.y * 0.35);
        n.x -= (wide * 6.0 * loose * cos(a)) * n.y;
    } else if (uKind == TURTLE) {
        float a = 1.35 * uSecs + beat;
        if (aTint.x == LIMB) {
            // From the shoulder, the tip later than the root.
            bool front = p.x > -0.28 && (p.x > 0.0 || abs(p.y) > 0.42);
            float side = sign(p.y), out_ = aTint.w, root = abs(p.y) - out_;
            float t = front ? 0.56 * sin(a - out_) + 0.12 : 0.16 * sin(a + 1.2);
            float edge = aTint.y;
            p.y = side * (root + out_ * cos(t));
            p.z += out_ * sin(t);
            if (front) {
                p.x += out_ * (0.26 * cos(a - 0.6) - 0.06);
                // The blade turns with the stroke.
                float twist = cos(a - out_) * smoothstep(0.05, 0.4, out_);
                p.z -= 0.055 * edge * twist;
                n.x += 0.65 * twist * n.z;
            }
            n.yz = turn(side * t) * n.yz;
        } else if (aTint.x == SKIN || aTint.x == EYE) {
            float ahead = smoothstep(0.38, 0.70, p.x);
            p.z += 0.020 * ahead * sin(a + 0.8);
            p.y += 0.030 * ahead * sin(0.31 * uSecs + beat);
        }
        p.z += 0.014 * sin(a + 2.6);
    } else if (uKind == MANTA) {
        float a = 0.95 * uSecs + beat, out_ = abs(p.y);
        p.z += out_ * out_ * 0.40 * sin(a - 1.7 * out_) + 0.03 * sin(a - 1.6);
        if (aTint.x == TAIL) p.y += 0.05 * (p.x + 0.24) * sin(1.2 * uSecs + 5.0 * p.x);
        n.y -= sign(p.y) * 0.8 * out_ * sin(a - 1.7 * out_);
        // It leans, now to one side and now to the other.
        mat2 lean = turn(0.34 * sin(0.21 * uSecs + beat) + 0.30 * sign(cos(place.w)));
        p.yz = lean * p.yz;
        n.yz = lean * n.yz;
    } else {
        float a = 1.5 * uSecs + beat, pulse = sin(a) + 0.35 * sin(2.0 * a + 0.6);
        float down = clamp(0.42 - p.z, 0.0, 1.6);
        p.xy *= 1.0 + (0.13 * pulse) * smoothstep(0.0, 0.5, down) * (aTint.x == 0.0 ? 1.0 : 0.8);
        p.z += 0.055 * pulse * (1.0 - smoothstep(0.0, 0.5, down));
        if (aTint.x > 0.5) p.xy += aTint.w * aTint.w * 0.24 * vec2(sin(0.8 * uSecs + beat + 2.8 * p.z), cos(0.65 * uSecs + 1.7 * beat + 2.3 * p.z));
    }
    // Up or down its way, then round to where it goes.
    float c = cos(how.z), s = sin(how.z);
    mat2 tip = mat2(c, s, -s, c);
    p.xz = tip * p.xz;
    n.xz = tip * n.xz;
    mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
    p.xy = round_ * p.xy;
    n.xy = round_ * n.xy;
    vAt = place.xyz + p * how.x;
    vFaces = n;
    vTint = aTint;
    vOwn = how.w;
    gl_Position = uSee * vec4(vAt, 1.0);
}
