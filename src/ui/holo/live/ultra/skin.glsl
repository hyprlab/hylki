// What the coats of things are laid on with: skins from three sides, noise,
// and how much of either a point of the picture takes in.
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uSize;
uniform highp sampler3D uBlock;
uniform highp sampler2DArray uSkins;

vec3 gOut;               // the way the thing faces there, as it lies itself
// How far it is on the thing from this point of the picture to the next, one
// way and the other, and at least: beside this point there may be another
// thing, so the card cannot tell.
vec3 gAcross, gUp;
float gPixel;

// The noise at `p`, which has `size` meters to the block.
vec4 noise_(vec3 p, float size) {
    return textureLod(uBlock, p, log2(gPixel * 64.0 / size));
}

// A skin laid on from three sides, `size` meters to the sheet: how high it is
// there, how it leans, and which of its patches this is.
vec2 skin(float which, vec3 p, float size, out vec3 lean) {
    vec3 w = pow(abs(gOut), vec3(5.0));
    w /= w.x + w.y + w.z;
    p /= size;
    vec3 x = gAcross / size, y = gUp / size;
    vec4 a = textureGrad(uSkins, vec3(p.yz, which), x.yz, y.yz), b = textureGrad(uSkins, vec3(p.zx + 0.37, which), x.zx, y.zx), c = textureGrad(uSkins, vec3(p.xy + 0.71, which), x.xy, y.xy);
    vec2 sa = a.gb * 2.0 - 1.0, sb = b.gb * 2.0 - 1.0, sc = c.gb * 2.0 - 1.0;
    lean = w.x * vec3(0.0, sa) + w.y * vec3(sb.y, 0.0, sb.x) + w.z * vec3(sc, 0.0);
    return w.x * a.ra + w.y * b.ra + w.z * c.ra;
}

// Find that out for a point `off` from the eye on what faces `n` and is
// turned by `turn`: to the next points on the plane it lies in, which is never
// seen quite from its edge.
void measure(vec3 off, vec3 n, mat3 turn) {
    vec3 dir = normalize(off);
    float deep_ = dot(off, uAhead), steep = min(dot(n, dir), -0.12);
    vec3 across = uRight * (2.0 * deep_ / uSize.x), up = uUp * (2.0 * deep_ / uSize.y);
    gAcross = (across - dir * (dot(n, across) / steep)) * turn;
    gUp = (up - dir * (dot(n, up) / steep)) * turn;
    gPixel = length(off) / uSize.y;
}

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}
