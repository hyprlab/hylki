// What of a butterfly is seen at a point: coat.frag looks up its scales.
in vec3 vRest;
in vec3 vFaces;
in vec4 vTint;
in vec4 vIs;
in vec4 vWas;
uniform vec3 uEye;

void main() {
    vec3 n = normalize(vFaces);
    float which = vTint.x;
    if (vTint.w < 1.5 && dot(n, vRest - uEye) > 0.0) {
        // The sheet after it is of the other side.
        n = -n;
        which += 0.94 / 31.0;
    }
    oBase = vec4(which, vTint.yz, 0.0);
    oFaces = vec4(0.0);
    oGlow = vec4(moved(vIs, vWas), folded(n));
    oPlace = vec4(vRest, FLIES);
}
