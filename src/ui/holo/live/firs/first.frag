// Which thing is seen at a point and where on it: coat.frag makes a color of
// that.
in vec3 vRest;
in vec3 vFaces;
in vec4 vTint;
flat in vec3 vWhich;
in vec4 vIs;
in vec4 vWas;
uniform vec3 uEye;

void main() {
    int kind = int(vTint.x);
    if (kind == SPRAY && is_air(vTint)) discard;
    vec3 off = vRest - uEye, n = normalize(vFaces);
    if (dot(n, off) > 0.0) {
        // Snow and bark have no back: seen from there it is no more than a
        // rim of them.
        if (kind == SPRAY || kind == STRAW || kind == LEAF) n = -n;
        else n = normalize(n - 1.02 * dot(n, off) / dot(off, off) * off);
    }
    oBase = vTint;
    oFaces = vec4(vWhich.xy, 0.0, vWhich.z);
    if (kind == SPRAY) {
        // Which way the twig goes, for how its needles lean.
        vec3 px = dFdx(vRest), py = dFdy(vRest), a = cross(py, n), b = cross(n, px);
        float all = dot(px, a), way = all < 0.0 ? -1.0 : 1.0;
        vec3 along = way * (dFdx(vTint.w) * a + dFdy(vTint.w) * b), across = way * (dFdx(vTint.y) * a + dFdy(vTint.y) * b);
        mat3 f = framed(n);
        oFaces.z = atan(dot(along, f[1]), dot(along, f[0])) + (dot(cross(n, along), across) < 0.0 ? 10.0 : 0.0);
    }
    // Snow says so, for the light that goes on under its skin; what shines
    // gets a ray for what is mirrored in it.
    float sort_ = kind == SNOW || kind == GROUND ? 1.1 : kind == ICE ? 1.9 : kind == BERRY ? 1.7 : kind == STONE ? 1.45 : 1.0;
    oGlow = vec4(moved(vIs, vWas), folded(n));
    oPlace = vec4(vRest, sort_);
}
