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
    vec3 off = vRest - uEye, n = normalize(vFaces);
    int kind = int(vTint.x);
    if (kind < SOIL && dot(n, off) > 0.0) n = -n;
    oBase = vTint;
    oFaces = vec4(vWhich.xy, 0.0, vWhich.z);
    if (kind < SOIL && kind != SEED && kind != HEART && kind != DARKS && dot(off, off) < 900.0) {
        // Which way its tip lies, for its veins, and how wide half of it is.
        vec3 px = dFdx(vRest), py = dFdy(vRest), a = cross(py, n), b = cross(n, px);
        float all = dot(px, a), way = all < 0.0 ? -1.0 : 1.0;
        vec3 across = way * (dFdx(vTint.y) * a + dFdy(vTint.y) * b);
        mat3 f = framed(n);
        oFaces.z = atan(dot(across, f[1]), dot(across, f[0]));
        oFaces.w = clamp(abs(all) / max(length(across), 1e-12), 0.0003, 0.5);
    }
    oGlow = vec4(moved(vIs, vWas), folded(n));
    oPlace = vec4(vRest, 1.0 + (kind == BUTTERCUP ? 0.6 : 0.0));
}
