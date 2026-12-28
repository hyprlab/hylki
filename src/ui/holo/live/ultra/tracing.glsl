// What every scene that traces rays has: the things there are, chance, and
// what a ray meets.
layout(local_size_x = 8, local_size_y = 8) in;

struct Point { uint faces, tint; };
struct Made { uint order, points, how, pad; };

layout(set = 0, binding = 0) uniform accelerationStructureEXT all;
layout(set = 0, binding = 1) readonly buffer Points { Point points[]; };
layout(set = 0, binding = 2) readonly buffer Order { uint order[]; };
layout(set = 0, binding = 3) readonly buffer Kinds { Made kinds[]; };
layout(set = 0, binding = 4, rgba32f) uniform readonly image2D place_;
layout(set = 0, binding = 5, rgba16f) uniform readonly image2D faces_;
layout(set = 0, binding = 6, rgba16f) uniform writeonly image2D sun_;
layout(set = 0, binding = 7, rgba16f) uniform writeonly image2D light_;
const float PI = 3.14159265;

uint gSeed;
int gTurn;               // the number of this picture
uint gMeets = 0xFFu;     // what rays meet: 1 is all but what moves

float roll() {
    gSeed = gSeed * 747796405u + 2891336453u;
    uint w = ((gSeed >> ((gSeed >> 28u) + 4u)) ^ gSeed) * 277803737u;
    return float((w >> 22u) ^ w) / 4294967295.0;
}

// Two numbers that are spread evenly over the pictures that follow, and over
// the points next to each other.
vec2 pick(int which) {
    ivec2 p = ivec2(gl_GlobalInvocationID.xy) + 37 * which;
    float a = fract(52.9829189 * fract(dot(vec2(p), vec2(0.06711056, 0.00583715))));
    float b = fract(52.9829189 * fract(dot(vec2(p.yx + 71), vec2(0.06711056, 0.00583715))));
    return fract(vec2(a, b) + float(gTurn % 1024 + 17 * which) * vec2(0.7548776662, 0.5698402910));
}

mat3 around(vec3 n) {
    vec3 a = abs(n.z) < 0.9 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
    vec3 side = normalize(cross(a, n));
    return mat3(side, cross(n, side), n);
}

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

bool free_(vec3 from, vec3 way, float far) {
    rayQueryEXT ray;
    rayQueryInitializeEXT(ray, all, gl_RayFlagsTerminateOnFirstHitEXT | gl_RayFlagsOpaqueEXT, gMeets, from, 0.0, way, far);
    while (rayQueryProceedEXT(ray)) {}
    return rayQueryGetIntersectionTypeEXT(ray, true) == gl_RayQueryCommittedIntersectionNoneEXT;
}

// What a ray meets first: how far off, which thing it is, which way that
// faces, and the four numbers of its points.
struct Met { float off; uint what; vec3 n; vec4 tint; };

bool meets(vec3 from, vec3 way, float far, out Met met) {
    rayQueryEXT ray;
    rayQueryInitializeEXT(ray, all, gl_RayFlagsOpaqueEXT, gMeets, from, 0.0, way, far);
    while (rayQueryProceedEXT(ray)) {}
    met = Met(far, 0u, vec3(0.0), vec4(0.0));
    if (rayQueryGetIntersectionTypeEXT(ray, true) == gl_RayQueryCommittedIntersectionNoneEXT) return false;
    met.off = rayQueryGetIntersectionTEXT(ray, true);
    met.what = uint(rayQueryGetIntersectionInstanceCustomIndexEXT(ray, true));
    Made made = kinds[met.what & 0xFFFFu];
    uint first = made.order + 3u * uint(rayQueryGetIntersectionPrimitiveIndexEXT(ray, true));
    vec2 b = rayQueryGetIntersectionBarycentricsEXT(ray, true);
    vec3 part = vec3(1.0 - b.x - b.y, b);
    for (int i = 0; i < 3; i++) {
        Point p = points[made.points + order[first + i]];
        met.n += part[i] * unfold(unpackSnorm2x16(p.faces));
        met.tint += part[i] * unpackUnorm4x8(p.tint);
    }
    met.n = normalize(mat3(rayQueryGetIntersectionObjectToWorldEXT(ray, true)) * met.n);
    if (dot(met.n, way) > 0.0) met.n = -met.n;
    return true;
}
