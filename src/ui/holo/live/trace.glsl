// Light followed backwards: from the eye to what it sees, and on from there
// to where that has its light from. A scene says what there is and what it
// is made of; this adds up what comes back.
in vec2 vUv;
in vec2 vPart;
#ifdef SURFACES
ON(0) out vec4 oBase;    // what things are made of, and how far off they are
ON(1) out vec4 oFaces;   // which way they face, and whether anything is there
ON(2) out vec4 oGlow;    // what light they give themselves, and the scene's mark
#else
out vec4 oColor;
#endif

const float TAU = 6.2831853;

uniform highp sampler3D uBlock;
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uSize;
uniform int uLayer;
uniform int uTurn;
uniform float uShare;

uint luck;
// The how manieth stretch of a path this is; -1 on the way to a lamp.
int leg = 0;

float rnd() {
    luck = luck * 747796405u + 2891336453u;
    uint w = ((luck >> ((luck >> 28u) + 4u)) ^ luck) * 277803737u;
    return float(((w >> 22u) ^ w) >> 8u) / 16777216.0;
}

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec3 hash3(vec2 p) {
    return vec3(hash(p), hash(p + 17.13), hash(p + 41.71));
}

// The noise block: billows, frays, and two that are only soft.
vec4 block(vec3 p) {
    return textureLod(uBlock, p, 0.0);
}

mat2 turn(float a) {
    float s = sin(a), c = cos(a);
    return mat2(c, s, -s, c);
}

float box(vec3 p, vec3 half_, float r) {
    vec3 q = abs(p) - half_ + r;
    return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}

float box2(vec2 p, vec2 half_) {
    vec2 q = abs(p) - half_;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0);
}

float rod(vec3 p, vec3 a, vec3 b, float r) {
    vec3 pa = p - a, ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0)) - r;
}

float melt(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

vec2 nearer(vec2 a, vec2 b) {
    return a.x < b.x ? a : b;
}

// What a place is made of.
struct Stuff {
    vec3 base;
    vec3 glow;    // the light it gives itself
    float gloss;  // how much of it mirrors, seen straight on
    float rough;  // how unevenly it does
};

// How far it is to the next thing, and which it is.
vec2 scene(vec3 p);
Stuff stuff(float what, vec3 p, inout vec3 n, vec3 dir);
// The light lamps throw on a place, by a ray to one of them.
vec3 lamps(vec3 p, vec3 n);
vec3 beyond(vec3 dir);

vec2 follow(vec3 from, vec3 dir, float most, int steps) {
    float t = 0.002;
    vec2 d = vec2(1.0, -1.0);
    for (int i = 0; i < steps; i++) {
        d = scene(from + dir * t);
        if (abs(d.x) < 0.0004 * (1.0 + t)) return vec2(t, d.y);
        t += d.x;
        if (t > most) break;
    }
    // Light that was thrown on and has not got there yet has met nothing.
    return vec2(t, t > most || (leg > 0 && d.x > 0.05) ? -1.0 : d.y);
}

vec3 facing(vec3 p, float by) {
    vec2 e = vec2(1.0, -1.0);
    return normalize(e.xyy * scene(p + e.xyy * by).x + e.yyx * scene(p + e.yyx * by).x
                   + e.yxy * scene(p + e.yxy * by).x + e.xxx * scene(p + e.xxx * by).x);
}

// Whether anything stands between two places.
float clear(vec3 from, vec3 to) {
    vec3 way = to - from;
    float far = length(way);
    way /= far;
    float t = 0.012, open = 1.0;
    int was = leg;
    leg = -1;
    for (int i = 0; i < 72; i++) {
        float d = scene(from + way * t).x;
        if (d < 0.0006) { open = 0.0; break; }
        t += max(d, 0.002);
        if (t >= far) break;
    }
    leg = was;
    return open;
}

vec3 any_way() {
    float z = rnd() * 2.0 - 1.0, a = rnd() * TAU, r = sqrt(max(1.0 - z * z, 0.0));
    return vec3(r * cos(a), r * sin(a), z);
}

// A mark of the scene's own on what the eye sees, for what is drawn later.
float mark(float what, vec3 p);

// A thing that mirrors perfectly has a gloss of 1 and is looked through to
// what is in it. `far` is the way to where the light then comes from.
bool sight(inout vec3 from, inout vec3 dir, float most, out vec3 n, out Stuff s, out float far, out float marked) {
    far = 0.0;
    marked = 0.0;
    for (int k = 0; k < 2; k++) {
        leg = 0;
        vec2 hit = follow(from, dir, most, 200);
        if (k == 0) marked = mark(hit.y, from + dir * hit.x);
        far += hit.x;
        if (hit.y < 0.0) return false;
        vec3 p = from + dir * hit.x;
        n = facing(p, 0.0006 + 0.0004 * hit.x);
        s = stuff(hit.y, p, n, dir);
        if (dot(n, dir) > 0.0) n = normalize(n - 1.02 * dot(n, dir) * dir);
        from = p + n * 0.003;
        if (s.gloss < 1.0) return true;
        dir = reflect(dir, n);
    }
    return true;
}

#ifdef SURFACES
void look(vec3 from, vec3 dir) {
    vec3 n = -dir;
    Stuff s = Stuff(vec3(0.0), vec3(0.0), 0.0, 1.0);
    float far, marked;
    bool there = sight(from, dir, MOST, n, s, far, marked);
    oBase = vec4(there ? max(s.base, 0.02) : vec3(0.0), min(far, MOST)) * uShare;
    oFaces = vec4(there ? n : -dir, there ? 0.0 : 1.0) * uShare;
    oGlow = vec4(there ? min(s.glow, vec3(24.0)) : vec3(0.0), marked) * uShare;
}
#else
// The light on what is seen, without its own color: that is put to it again
// once the light has been smoothed.
void look(vec3 from, vec3 dir) {
    vec3 n;
    Stuff s;
    float far, marked;
    oColor = vec4(0.0);
    if (!sight(from, dir, MOST, n, s, far, marked)) return;
    vec3 sum = vec3(0.0), left = vec3(1.0), base = max(s.base, 0.02);
    bool seen = false;
    for (int k = 0; k < TURNS; k++) {
        if (k > 0) {
            leg = k;
            vec2 hit = follow(from, dir, MOST, 80);
            if (hit.y < 0.0) {
                sum += left * beyond(dir);
                break;
            }
            vec3 p = from + dir * hit.x;
            n = facing(p, 0.0010 + 0.0006 * hit.x);
            s = stuff(hit.y, p, n, dir);
            if (dot(n, dir) > 0.0) n = -n;
            from = p + n * 0.004;
            // Lamps are asked for their light, so they are not to give it
            // twice.
            if (seen) sum += left * min(s.glow, vec3(4.0));
        }
        float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 5.0);
        float mirror = clamp(s.gloss + graze * (1.0 - s.rough) * step(0.001, s.gloss), 0.0, 0.9);
        if (rnd() < mirror) {
            // What a gloss throws back has none of the thing's color.
            if (k == 0) left /= base;
            dir = normalize(reflect(dir, n) + any_way() * s.rough);
            if (dot(dir, n) < 0.0) dir = reflect(dir, n);
            seen = true;
        } else {
            if (k > 0) left *= s.base;
            vec3 light = left * lamps(from, n);
            sum += k == 0 ? light : min(light, vec3(LUMP));
            dir = normalize(n + any_way() * 0.999);
            seen = false;
        }
    }
    oColor = vec4(min(sum, vec3(40.0)), 1.0) * uShare;
}
#endif

void main() {
    uvec2 at = uvec2(gl_FragCoord.xy);
    luck = at.x * 1973u + at.y * 9277u + uint(uTurn) * 26699u + uint(uLayer) * 71933u + 1u;
    luck = (luck ^ (luck >> 15u)) * 2246822519u;
    luck ^= luck >> 13u;
    vec2 off = vec2(rnd() + rnd(), rnd() + rnd()) - 1.0;
    vec2 to = (gl_FragCoord.xy + off * 0.75) / uSize * 2.0 - 1.0;
    look(uEye, normalize(uAhead + to.x * uRight + to.y * uUp));
}
