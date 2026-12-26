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
#ifdef MADE
uniform highp sampler2D uPlacesWas;
uniform int uFirstWas;    // the same as uFirst, in the picture before, and
uniform int uManyWas;     // how many of them there were
uniform float uBefore;
uniform vec2 uShift;
out vec3 vRest;
out vec3 vStill;
out vec4 vIs;
out vec4 vWas;
#endif

const float TAU = 6.2831853, PI_ = 3.1415927;
// The places along an arm of an octopus and along a moray, as octopus.rs and
// morays.rs have them. At the end of the table are the two octopuses,
// before them the four morays, and before those the crabs.
const int NODES = 22, LONG = 24, SOFT = 2 * (8 * NODES + 2), CRABS = SOFT + 4 * LONG;

mat2 turn(float a) {
    float s = sin(a), c = cos(a);
    return mat2(c, s, -s, c);
}

// The moment it is shown at.
float gSecs = 0.0;
// Its own number below 1, and how far it is bent into a turn, -1 to 1.
float gOwn = 0.0, gBend = 0.0;
// Whether it is where it was in the last picture that is asked for.
bool gWas = false;
// Half as wide as a thread is, for it to be laid across the view.
float gSide = 0.0;

// No two strokes of a jellyfish are as strong.
float strong(float t) {
    return 0.68 + 0.40 * fract(sin(floor(t) * 12.99 + gOwn * 78.2) * 437.58);
}

// How far it has drawn its bell together: quickly, then it lets go, and the
// bell springs open a little too far and comes back.
float drawn(float t) {
    float all = strong(t);
    t = fract(t);
    if (t < 0.24) return all * smoothstep(0.0, 0.24, t);
    float u = t - 0.24;
    return all * exp(-3.3 * u) * (cos(5.4 * u) + 0.61 * sin(5.4 * u)) * (1.0 - smoothstep(0.80, 1.0, t));
}

// How far one stroke takes it, of its own size.
const float THROW = 0.46;

// How far each stroke has thrown it ahead of its even way, once the water it
// has pushed out gets hold of it.
float thrown(float t) {
    float all = strong(t);
    t = fract(t);
    return all * (smoothstep(0.03, 0.46, t) - t) - 0.22;
}

// Its bell from the middle to a place `down` toward the rim, as far out and
// as high: always as long, so where it draws together it grows taller. Also
// which way it runs there.
vec4 bell(float down, float t) {
    const int STEPS = 14;
    vec2 at = vec2(0.0), way = vec2(1.0, 0.0);
    float step_ = down / float(STEPS);
    for (int i = 0; i < STEPS; i++) {
        float s = (float(i) + 0.5) * step_;
        // A stroke begins at the crown and reaches the rim last, which
        // trails: it flares as the bell closes and curls in after it.
        float c = drawn(t - 0.17 * s), after = drawn(t - 0.17 * s - 0.13);
        float open = 1.50 * pow(s, 1.45) + 0.10;
        float shut = 1.72 * pow(s, 0.72);
        float a = mix(open, shut, c * 0.86) + smoothstep(0.62, 1.0, s) * (1.35 * after - 0.75 * c - 0.22);
        way = vec2(cos(a), -sin(a));
        at += way * step_ * 0.66;
    }
    return vec4(at.x, at.y + 0.10 + 0.05 * gOwn, way);
}

// A slow stir in the water, not the same from place to place.
vec2 stir(float t, float own) {
    return vec2(sin(t + own) + 0.6 * sin(1.7 * t + 2.3 * own), cos(0.83 * t + 1.7 * own) + 0.6 * sin(1.41 * t + 0.7 * own + 1.0));
}

// It never keeps a straight way: where it has strayed to at `secs`.
vec2 stray(float secs, float beat) {
    return 0.26 * stir(0.46 * secs + 2.0 * beat, gOwn * 6.0);
}

// How it lies in the water then: it leans the way it strays.
mat3 lies(float secs, float beat) {
    vec2 k = 1.5 * (stray(secs + 0.35, beat) - stray(secs - 0.35, beat)) / 0.7;
    k += 0.10 * stir(0.9 * secs + beat, 3.0 + gOwn * 5.0);
    vec3 up = normalize(vec3(k, 1.0)), side = normalize(vec3(up.z, 0.0, -up.x));
    return mat3(side, cross(up, side), up);
}

// A place on the bell. Its edge is as soft as cloth: slow waves run round
// it, and one side of it is always a little ahead of the other.
vec3 dome(float a, float down, float t, float secs, float beat, out vec3 n) {
    vec4 b = bell(down, t + 0.055 * sin(a + beat + 0.21 * secs));
    vec2 out_ = vec2(cos(a), sin(a)), along_ = vec2(-out_.y, out_.x);
    float soft = smoothstep(0.30, 1.0, down);
    float p = 2.0 * a + 1.10 * secs + beat, q = 3.0 * a - 1.45 * secs + 2.0 * beat, r = 5.0 * a + 1.9 * secs;
    float wave = 0.060 * sin(p) + 0.050 * sin(q) + 0.022 * sin(r);
    float turns = 0.120 * cos(p) + 0.150 * cos(q) + 0.110 * cos(r);
    vec3 at = vec3(out_ * b.x * (1.0 + soft * wave), b.y + 0.95 * soft * soft * (0.045 * cos(p + 0.7) + 0.040 * sin(q + 1.1) + 0.016 * cos(r)));
    n = normalize(vec3(-b.w * out_ - along_ * soft * turns, b.z));
    return at;
}

vec3 jelly(vec4 how, inout vec3 n) {
    float part = aTint.x, down = aTint.z, beat = how.y;
    float quick = 0.27 + 0.09 * gOwn, t = gSecs * quick + beat, a = TAU * aTint.y;
    vec3 p;
    if (part <= LINING) {
        p = dome(a, down, t, gSecs, beat, n);
        vec2 out_ = vec2(cos(a), sin(a));
        p.xy *= 1.0 + 0.035 * smoothstep(0.86, 1.0, down) * cos(16.0 * a);
        // Folds run down where it is drawn together.
        float fold = max(drawn(t - 0.17 * down), 0.0) * smoothstep(0.45, 1.0, down);
        p.xy *= 1.0 + 0.050 * fold * cos(16.0 * a + 0.6);
        n.xy += 0.55 * fold * sin(16.0 * a + 0.6) * vec2(-out_.y, out_.x);
        if (part == LINING) p -= n * 0.055 * (1.0 - down * down * 0.85);
        // The crown leads and the rest gives way to the water.
        mat3 lie = lies(gSecs - 0.55 * down, beat);
        p = lie * p;
        n = lie * n;
        p.xy += stray(gSecs, beat);
        p.z += THROW * thrown(t);
        return p;
    }
    // What hangs from it goes where the bell went, the farther down the
    // later: each stroke, each lean and each stray runs along it.
    float mine = TAU * fract(aTint.y * 7.31 + gOwn), long_;
    bool thin = part == THREAD;
    if (thin) long_ = 1.45 * abs(aTint.w) * (1.0 + 0.20 * sin(0.42 * gSecs + mine));
    else long_ = 1.20 + 0.30 * sin(a * 3.0 + gOwn * 6.0) + 0.12 * sin(0.5 * gSecs + mine);
    float late = (thin ? 2.1 : 1.7) * long_ * down * (1.0 + 0.18 * sin(mine));
    float then = gSecs - late, was = t - 0.10 - 0.62 * down;
    vec3 unused;
    if (thin) {
        // It is drawn in below the bell, and hangs loose.
        p = dome(a, 1.0, mix(t, was, smoothstep(0.0, 0.25, down)), then, beat, unused);
        p.xy *= 1.0 - 0.50 * smoothstep(0.08, 0.9, down);
        n = vec3(cos(a), sin(a), 0.0);
    } else {
        float r = 0.035 + 0.070 * smoothstep(0.0, 0.3, down) + 0.09 * max(drawn(was), 0.0) * down;
        p = vec3(vec2(cos(a), sin(a)) * r, bell(0.02, t).y - 0.05);
    }
    p = lies(gSecs - 0.55 - 0.45 * late, beat) * p;
    p.xy += stray(then, beat);
    p.z -= long_ * down * (0.94 + 0.06 * cos(mine + 0.6 * gSecs));
    p.z += THROW * mix(thrown(t), thrown(was), smoothstep(0.0, 0.6, down));
    // Each has a will of its own as well, and more of it when the pull of a
    // stroke has gone.
    float slack = 1.0 - 0.60 * clamp(drawn(was + 0.05), 0.0, 1.0), loose = smoothstep(0.0, 0.9, down) * (0.35 + 0.65 * down);
    p.xy += (thin ? 0.150 : 0.115) * loose * stir(0.62 * gSecs - 3.4 * down * long_ * 0.6, mine);
    p.xy += (thin ? 0.034 : 0.046) * slack * smoothstep(0.03, 0.4, down) * stir(1.15 * gSecs - 7.5 * down, 2.0 * mine);
    // The whole of it trails behind on its way.
    p.x -= 0.22 * down * down * long_ * abs(how.z);
    if (thin) {
        gSide = sign(aTint.w) * mix(0.0065, 0.0022, down);
    } else {
        // Broad and ruffled above, thin and curled below; two to an arm.
        bool other = aTint.w > 0.0;
        float side = other ? aTint.w - 4.0 : aTint.w + 4.0;
        float wide = 0.135 * smoothstep(-0.03, 0.22, down) * pow(1.0 - down, 0.75) + 0.005;
        wide *= 1.0 + 0.30 * sin(7.0 * down - 1.6 * gSecs + mine);
        float spin = a + (other ? 1.57 : 0.0) + 3.4 * down + 0.8 * sin(0.7 * gSecs - 5.0 * down + gOwn * 6.0);
        vec3 to = vec3(cos(spin), sin(spin), 0.0), up = vec3(-to.y, to.x, 0.0);
        float ruff = 36.0 * down + 2.0 * a + (other ? 1.3 : 0.0) + 1.8 * sin(8.0 * down + a + 0.4 * gSecs) - 1.7 * gSecs;
        float edge = side * side * wide * smoothstep(0.05, 0.30, down);
        p += to * side * wide + up * edge * 0.95 * sin(ruff) + vec3(0.0, 0.0, edge * 0.50 * cos(ruff));
        n = normalize(up + 0.9 * side * cos(ruff) * to + vec3(0.0, 0.0, 0.5 * sin(ruff)));
    }
    return p;
}

// All of these are in dwellers.vert.
vec4 four(int column, int line);
void squid(float beat, inout vec3 p, inout vec3 n);
void seahorse(float beat, float steep, inout vec3 p, inout vec3 n);
void crab(float steps, inout vec3 p, inout vec3 n);
vec3 octopus(vec4 place, vec4 how, out vec3 n);
vec3 moray(vec4 how, out vec3 n);

// Where the point is with the animal at `place`, and which way it faces there.
vec3 swims(vec4 place, vec4 how, out vec3 n) {
    vec3 p = aPos3;
    n = aNormal;
    gSide = 0.0;
    float beat = how.y;
    gOwn = fract(how.w);
    gBend = floor(how.w) / 100.0;
    if (uKind == OCTOPUS) return octopus(place, how, n);
    if (uKind == MORAY) return moray(how, n);
    if (uKind <= SHARK) {
        // A wave runs down the body and is widest at the tail. The deep ones
        // hold their bodies stiffer.
        bool stiff = uKind >= TANG && uKind <= ANGEL || uKind >= FLAME && uKind <= COPPER;
        float quick = uKind == SHARK ? 3.2 : 8.5 / (0.6 + how.x), loose = pow(max((stiff ? 0.22 : 0.40) - p.x, 0.0), 1.6);
        float a = 6.0 * p.x + quick * gSecs + beat * 7.0, wide = uKind == SHARK ? 0.16 : 0.24;
        // A few strokes, and then they let themselves glide.
        if (uKind < SHARK) wide *= 0.35 + 0.65 * smoothstep(-0.5, 0.6, sin(0.9 * gSecs + beat * 3.0) + 0.6 * sin(0.37 * gSecs + beat));
        if (aTint.x == OAR) {
            // These row, first one edge and then the other.
            float side = sign(p.y), out_ = aTint.w, b = 0.75 * quick * gSecs + beat * 5.0 + side * 0.4 + aTint.y * 0.16;
            p.y += side * out_ * (0.42 * sin(b) + 0.10);
            p.x += out_ * 0.30 * (1.0 - cos(b));
            p.z += out_ * 0.22 * cos(b + aTint.y * 0.10);
            n = normalize(n + vec3(0.5 * sin(b) * side, 0.0, 0.3 * cos(b)));
        }
        p.y += wide * loose * sin(a);
        // To turn it bends, its tail the most.
        float curl = 0.62 * gBend * (p.x < 0.0 ? 1.3 : 0.7);
        p.y += curl * p.x * p.x;
        n.x -= 2.0 * curl * p.x * n.y;
        // What is thin trails after and ripples.
        if (aTint.x == FIN || aTint.x == TAIL) p.y += 0.020 * aTint.z * aTint.z * sin(a - 1.3 - aTint.y * 0.35);
        n.x -= (wide * 6.0 * loose * cos(a)) * n.y;
    } else if (uKind == TURTLE) {
        float a = 1.35 * gSecs + beat;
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
            p.y += 0.030 * ahead * sin(0.31 * gSecs + beat);
        }
        p.z += 0.014 * sin(a + 2.6);
    } else if (uKind == MANTA) {
        float a = 0.95 * gSecs + beat, out_ = abs(p.y);
        p.z += out_ * out_ * 0.40 * sin(a - 1.7 * out_) + 0.03 * sin(a - 1.6);
        if (aTint.x == TAIL) p.y += 0.05 * (p.x + 0.24) * sin(1.2 * gSecs + 5.0 * p.x);
        n.y -= sign(p.y) * 0.8 * out_ * sin(a - 1.7 * out_);
        // It leans, now to one side and now to the other.
        mat2 lean = turn(0.34 * sin(0.21 * gSecs + beat) + 0.30 * sign(cos(place.w)));
        p.yz = lean * p.yz;
        n.yz = lean * n.yz;
    } else if (uKind == SQUID) {
        squid(beat, p, n);
    } else if (uKind == CRAB) {
        crab(beat, p, n);
    } else if (uKind != JELLY) {
        seahorse(beat, how.z, p, n);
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
    vec3 at = place.xyz + p * how.x;
    // Never thinner than a point of the picture: it would break up.
    if (gSide != 0.0) at += normalize(uRight) * sign(gSide) * max(abs(gSide) * how.x, 0.62 * length(at - uEye) / uSize.y);
    return at;
}

void main() {
    ivec2 at = ivec2(uFirst + gl_InstanceID, 0);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    vOn = aPos3;
    vTint = aTint;
#ifdef MADE
    // Where it was in the last picture, and where it is with its body
    // straight: that is how the light finds it.
    gSecs = uBefore;
    gWas = true;
    vec3 unused;
    // As others come and go its place in the table is not always the same. One
    // that was not there yet has not moved.
    ivec2 then = ivec2(uFirstWas + gl_InstanceID, 0);
    bool here = gl_InstanceID < uManyWas;
    vec4 placeWas = here ? texelFetch(uPlacesWas, then, 0) : place, howWas = here ? texelFetch(uPlacesWas, then + ivec2(0, 1), 0) : how;
    vWas = uSee * vec4(swims(placeWas, howWas, unused), 1.0);
    float c = cos(how.z), s = sin(how.z);
    mat3 turns = mat3(cos(place.w), sin(place.w), 0.0, -sin(place.w), cos(place.w), 0.0, 0.0, 0.0, 1.0) * mat3(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c);
    vRest = place.xyz + turns * aPos3 * how.x;
    vStill = turns * aNormal;
    gWas = false;
#endif
    gSecs = uSecs;
    vAt = swims(place, how, vFaces);
    vOwn = gOwn;
    gl_Position = uSee * vec4(vAt, 1.0);
#ifdef MADE
    if (uKind == OCTOPUS || uKind == MORAY) {
        // They have no shape that they come back to.
        vRest = vAt;
        vStill = vFaces;
    }
    vIs = gl_Position;
    gl_Position.xy += uShift * vIs.w;
#endif
}
