// Which thing is seen at a point and where on it: coat.frag makes a color of
// that. For a leaf that is also which way its tip lies.
in vec3 vRest;
in vec3 vFaces;
in vec4 vTint;
flat in vec3 vWhich;
in vec4 vIs;
in vec4 vWas;
uniform vec3 uEye;

void main() {
    vec3 off = vRest - uEye, n = normalize(vFaces);
    if (dot(n, off) > 0.0) n = -n;
    oBase = vTint;
    oFaces = vec4(vWhich.xy, 0.0, vWhich.z);
    int kind = vWhich.z < -1.0 ? SOIL : int(vTint.x);
    float wet = kind == BARK || kind == STALK ? 0.45 : kind == ROCK || kind == PEBBLE ? 0.62 : kind == SOIL || kind == LITTER ? 0.40 : kind == FUNGUS ? 0.35 : 0.0;
    if (kind >= PETAL) {
        wet = kind == FERN || kind == GRASS || kind == PETAL ? 0.30 : 0.70;
        vec3 px = dFdx(vRest), py = dFdy(vRest), a = cross(py, n), b = cross(n, px);
        float all = dot(px, a), way = all < 0.0 ? -1.0 : 1.0;
        vec3 along = way * (dFdx(vTint.w) * a + dFdy(vTint.w) * b), across = way * (dFdx(vTint.y) * a + dFdy(vTint.y) * b);
        mat3 f = framed(n);
        oFaces.z = atan(dot(along, f[1]), dot(along, f[0])) + (dot(cross(n, along), across) < 0.0 ? 10.0 : 0.0);
        // How wide half of it is there.
        oFaces.w = clamp(abs(all) / max(length(across), 1e-12), 0.0005, 2.0);
    }
    oGlow = vec4(moved(vIs, vWas), folded(n));
    oPlace = vec4(vRest, 1.0 + wet);
}
