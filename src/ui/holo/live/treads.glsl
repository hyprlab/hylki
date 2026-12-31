// The prints of the birds, as treads.rs lays them out: fresh ones as sharp as
// so small a foot makes them, for three minutes, and then the snow that falls
// fills them, little by little.
uniform highp sampler2D uTreads;
uniform vec2 uWhen;      // the time in their round, and how long that is
const float STAYS = 180.0, FADES = 120.0;

// Where they lie, as in lawn.rs and treads.rs.
const vec2 TREAD_CORNER = vec2(-4.4, 3.4);
const float TREAD_SQUARE = 0.1;
const ivec2 TREAD_SQUARES = ivec2(92, 100);

vec4 tread(int n) {
    return texelFetch(uTreads, ivec2(n % 1024, n / 1024), 0);
}

float toe(vec2 p, vec2 to) {
    return length(p - to * clamp(dot(p, to) / dot(to, to), 0.0, 1.0));
}

// How deep a point is in a print that points along x, 0 to 1: three toes
// ahead and one behind, in the little hollow all of them made.
float printed(vec2 p, float soft) {
    float d = min(min(toe(p, vec2(0.0240, 0.0)), toe(p, vec2(-0.0165, 0.0))), min(toe(p, vec2(0.0195, 0.0105)), toe(p, vec2(0.0195, -0.0105))));
    float toes = 1.0 - smoothstep(0.0014, 0.0040 + soft, d);
    float hollow = 1.0 - smoothstep(0.35, 1.25, length((p - vec2(0.003, 0.0)) / vec2(0.030, 0.021)));
    return 0.70 * toes + 0.30 * hollow;
}

// How deep birds have trodden the snow at a place, and how much of an edge
// there is that faces the sun. From one point of the picture to the next it
// is `across` and `up` on the ground.
vec2 birds_trod(vec2 at, vec2 across, vec2 up) {
    ivec2 square = ivec2(floor((at - TREAD_CORNER) / TREAD_SQUARE));
    if (any(lessThan(square, ivec2(0))) || any(greaterThanEqual(square, TREAD_SQUARES))) return vec2(0.0);
    vec2 some = tread(square.y * TREAD_SQUARES.x + square.x).xy;
    vec2 all = vec2(0.0);
    float soft = 0.5 * length(across), reach = 0.036 + 0.5 * length(up);
    vec2 sunward = 0.007 * normalize(SUN.xy);
    for (int i = 0; i < int(some.y); i++) {
        vec4 is = tread(int(some.x) + i);
        vec2 off = at - is.xy;
        float age = mod(uWhen.x - is.z, uWhen.y);
        if (age > STAYS + FADES || dot(off, off) > reach * reach) continue;
        float a = mod(is.w, 10.0), size = is.w >= 10.0 ? 1.12 : 1.0;
        mat2 along = mat2(cos(a), -sin(a), sin(a), cos(a));
        // The ground is seen at such a slant that one point of the picture
        // may have all of a print in it.
        vec2 sum = vec2(0.0);
        for (int k = 0; k < 6; k++) {
            vec2 p = off + (float(k) - 2.5) / 6.0 * up + (float(k % 2) - 0.5) * 0.5 * across;
            float deep = printed(along * p * size, soft);
            sum += vec2(deep, max(printed(along * (p + sunward) * size, soft) - deep, 0.0));
        }
        all = max(all, sum / 6.0 * (1.0 - smoothstep(STAYS, STAYS + FADES, age)));
    }
    return all;
}

// What that makes of the light the snow gives back.
vec3 trodden_by_birds(vec2 trod) {
    return (1.0 - vec3(0.60, 0.52, 0.42) * trod.x) * (1.0 + 0.16 * trod.y);
}
