// Everything that swims, each in its own way.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // which part, two numbers of that part's, how far out it is
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform int uKind;       // 0 and 1 fish, 2 shark, 3 turtle, 4 manta, 5 jellyfish
uniform float uSecs;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
flat out int vCoat;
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
    if (uKind <= 2) {
        // A wave runs down the body and is widest at the tail.
        float quick = uKind == 2 ? 3.2 : 8.5 / (0.6 + how.x), loose = pow(max(0.42 - p.x, 0.0), 1.6);
        float a = 6.0 * p.x + quick * uSecs + beat * 7.0;
        p.y += (uKind == 2 ? 0.16 : 0.20) * loose * sin(a);
        n.xy += vec2(0.55 * loose * cos(a) * n.y, 0.0);
    } else if (uKind == 3) {
        float a = 1.35 * uSecs + beat, out_ = aTint.w;
        bool front = p.x > -0.2;
        p.z += out_ * (front ? 0.62 * sin(a) : 0.16 * sin(a + 1.2));
        p.x -= out_ * (front ? 0.28 * cos(a) : 0.10 * cos(a));
    } else if (uKind == 4) {
        float a = 0.95 * uSecs + beat, out_ = abs(p.y);
        p.z += out_ * out_ * 0.40 * sin(a - 1.7 * out_) + 0.03 * sin(a - 1.6);
        if (aTint.x == 1.0) p.y += 0.05 * (p.x + 0.24) * sin(1.2 * uSecs + 5.0 * p.x);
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
    vCoat = int(how.w + 0.5);
    gl_Position = uSee * vec4(vAt, 1.0);
}
