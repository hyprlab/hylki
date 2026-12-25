// Everything that swims, each in its own way.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // which part, and three numbers of that part's
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec3 uRight;
uniform vec2 uSize;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform int uKind;       // as in guests.rs
uniform float uSecs;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
flat out float vOwn;    // a number of its own, 0 to 1
out vec3 vOn;            // the place on it, before it moves

const float TAU = 6.2831853;

mat2 turn(float a) {
    float s = sin(a), c = cos(a);
    return mat2(c, s, -s, c);
}

// How far a jellyfish has drawn its bell together: quickly, then it lets go
// at its leisure and drifts for a while.
float drawn(float t) {
    t = fract(t);
    float in_ = smoothstep(0.0, 0.24, t);
    float out_ = 1.0 - smoothstep(0.22, 0.86, t);
    return in_ * out_ * out_ * (1.15 - 0.15 * t);
}

// How far one stroke takes it, of its own size.
const float THROW = 0.40;
// Half as wide as a thread is, for it to be laid across the view.
float gSide = 0.0;

// How far each stroke has thrown it ahead of its even way, once the water it
// has pushed out gets hold of it.
float thrown(float t) {
    t = fract(t);
    float goes = t < 0.42 ? smoothstep(0.03, 0.42, t) : 1.0;
    return goes - t - 0.28;
}

// Its bell from the middle to a place `down` toward the rim, as far out and
// as high: always as long, so where it draws together it grows taller. Also
// which way it runs there.
vec4 bell(float down, float t, float own) {
    const int STEPS = 14;
    vec2 at = vec2(0.0), way = vec2(1.0, 0.0);
    float step_ = down / float(STEPS);
    for (int i = 0; i < STEPS; i++) {
        float s = (float(i) + 0.5) * step_;
        // A stroke begins at the crown and reaches the rim last.
        float c = drawn(t - 0.13 * s);
        float open = 1.62 * pow(s, 1.55) + 0.10;
        // Open, the rim flares out again; drawn in, it curls under.
        open -= 0.34 * smoothstep(0.80, 1.0, s) * (1.0 - c);
        float shut = 1.72 * pow(s, 0.72) + 0.72 * smoothstep(0.66, 1.0, s);
        float a = mix(open, shut, c * 0.80);
        way = vec2(cos(a), -sin(a));
        at += way * step_ * 0.66;
    }
    return vec4(at.x, at.y + 0.10 + 0.05 * own, way);
}

// A slow stir in the water, not the same from place to place.
vec2 stir(float t, float own) {
    return vec2(sin(t + own) + 0.6 * sin(1.7 * t + 2.3 * own), cos(0.83 * t + 1.7 * own) + 0.6 * sin(1.41 * t + 0.7 * own + 1.0));
}

vec3 jelly(vec4 how, inout vec3 n) {
    float own = how.w, part = aTint.x, down = aTint.z;
    float t = uSecs * (0.30 + 0.09 * own) + how.y, a = TAU * aTint.y;
    vec2 out_ = vec2(cos(a), sin(a));
    vec3 p;
    if (part <= LINING) {
        // One side of it is always a little ahead of the other.
        float here = t + 0.035 * sin(a + how.y);
        vec4 b = bell(down, here, own);
        float lappets = 1.0 + 0.035 * smoothstep(0.86, 1.0, down) * cos(16.0 * a);
        p = vec3(out_ * b.x * lappets, b.y);
        n = normalize(vec3(-b.w * out_, b.z));
        // Folds run down where it is drawn together.
        float fold = drawn(here - 0.13 * down) * smoothstep(0.45, 1.0, down);
        p.xy *= 1.0 + 0.040 * fold * cos(16.0 * a + 0.6);
        n.xy += 0.55 * fold * sin(16.0 * a + 0.6) * vec2(-out_.y, out_.x);
        if (part == LINING) p -= n * 0.055 * (1.0 - down * down * 0.85);
        p.z += THROW * thrown(t);
        return p;
    }
    // What hangs from it is where the bell was a while ago, the longer ago
    // the farther down: each stroke runs along it and dies away.
    float late = t - 0.10 - 0.62 * down, long_;
    if (part == THREAD) {
        vec4 now = bell(1.0, t, own), was = bell(1.0, late, own);
        long_ = 2.3 * abs(aTint.w);
        float r = mix(now.x, mix(0.33, was.x, 0.35 + 0.65 * exp(-2.0 * down)), smoothstep(0.0, 0.10, down)) * (1.0 - 0.45 * smoothstep(0.15, 1.0, down));
        p = vec3(out_ * r, now.y - long_ * down);
        n = vec3(out_, 0.0);
    } else {
        long_ = 1.45 + 0.30 * sin(a * 3.0 + own * 6.0);
        float r = 0.035 + 0.060 * smoothstep(0.0, 0.3, down) + 0.045 * drawn(late) * down;
        p = vec3(out_ * r, bell(0.02, t, own).y - 0.05 - long_ * down);
    }
    // It is thrown ahead and they are pulled straight; then it slows, and
    // they catch up with it and hang in curves.
    p.z += THROW * mix(thrown(t), thrown(late), smoothstep(0.0, 0.6, down));
    float slack = 0.35 + 0.65 * (1.0 - drawn(late + 0.05));
    float loose = down * (0.45 + 0.55 * down), of_it = part == THREAD ? 0.35 * a : 3.6 * aTint.y;
    p.xy += 0.150 * loose * stir(0.50 * uSecs + how.y * 3.0 - 2.9 * down, own * 6.0 + of_it);
    p.xy += 0.030 * slack * smoothstep(0.05, 0.4, down) * stir(0.9 * uSecs - 9.0 * down, 2.0 * a + own * 9.0);
    // The whole of it trails behind on its way.
    p.x -= 0.30 * down * down * long_ * abs(how.z);
    if (part == THREAD) {
        gSide = sign(aTint.w) * mix(0.0065, 0.0022, down);
    } else {
        // Broad and ruffled above, thin and curled below; two to an arm.
        bool other = aTint.w > 0.0;
        float side = other ? aTint.w - 4.0 : aTint.w + 4.0;
        float wide = 0.120 * smoothstep(-0.03, 0.22, down) * pow(1.0 - down, 0.75) + 0.005;
        float spin = a + (other ? 1.57 : 0.0) + 2.6 * down + 0.5 * sin(0.5 * uSecs + 5.0 * down + own * 6.0);
        vec3 to = vec3(cos(spin), sin(spin), 0.0), up = vec3(-to.y, to.x, 0.0);
        float ruff = 42.0 * down + 2.0 * a + (other ? 1.3 : 0.0) + 1.4 * sin(9.0 * down + a) - 0.8 * uSecs;
        float edge = side * side * wide * smoothstep(0.05, 0.30, down);
        p += to * side * wide + up * edge * 0.80 * sin(ruff) + vec3(0.0, 0.0, edge * 0.40 * cos(ruff));
        n = normalize(up + 0.9 * side * cos(ruff) * to + vec3(0.0, 0.0, 0.5 * sin(ruff)));
    }
    return p;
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
        float a = 6.0 * p.x + quick * uSecs + beat * 7.0, wide = uKind == SHARK ? 0.16 : 0.24;
        // A few strokes, and then they let themselves glide.
        if (uKind < SHARK) wide *= 0.35 + 0.65 * smoothstep(-0.5, 0.6, sin(0.9 * uSecs + beat * 3.0) + 0.6 * sin(0.37 * uSecs + beat));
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
        p = jelly(how, n);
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
    // Never thinner than a point of the picture: it would break up.
    if (gSide != 0.0) vAt += normalize(uRight) * sign(gSide) * max(abs(gSide) * how.x, 0.62 * length(vAt - uEye) / uSize.y);
    vFaces = n;
    vTint = aTint;
    vOwn = how.w;
    gl_Position = uSee * vec4(vAt, 1.0);
}
