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
    if (vRest.z < -0.30) discard;
    vec3 off = vRest - uEye, n = normalize(vFaces);
    int kind = int(vTint.x + 0.002);
    if (kind != SAND && kind != HILL && dot(n, off) > 0.0) n = -n;
    oBase = vTint;
    oFaces = vec4(vWhich.xy, 0.0, vWhich.z);
    // What shines gets a ray for what is mirrored in it by turns with the
    // others: waxy leaves, and sand the water has just left.
    float wet = kind == PALM || kind == SHRUB || kind == FAN || kind == BANANA || kind == GRASS || kind == THICKET ? 0.55 : kind == NUT ? 0.35 : 0.0;
    oPlace = vec4(vRest, 1.0 + wet);
    if (kind == SAND) {
        float film = filmed(vRest.xy, vRest.z);
        if (film > 0.10) oPlace.w = 2.0 + 0.85 * min(film, 1.0);
    }
    oGlow = vec4(moved(vIs, vWas), folded(n));
}
