// Which thing is seen at a point and where on it: coat.frag makes a color of
// that. There are far more faces here than points, so this does little.
in vec3 vRest;
in vec3 vFaces;
in vec4 vTint;           // how open, made like what, how far out, how young
flat in vec3 vWhich;     // of the places, in two parts, and -1, or -2 for the bed
in vec4 vIs;
in vec4 vWas;
uniform vec3 uEye;
#ifdef FANS
uniform vec2 uSize;
uniform float uTurn;
uniform sampler2D uLeaves;
#endif

// See colony.rs.
const int FLESH = 8, MANTLE = 9;

void main() {
    vec3 off = vRest - uEye, n = normalize(vFaces);
    if (dot(n, off) > 0.0) n = -n;
    oBase = vTint;
#ifdef FANS
    // Its gaps are finer than the picture far off: it lets some points through
    // instead, others in each picture.
    vec2 leaf = texture(uLeaves, vTint.xz).rg;
    float shut = smoothstep(0.0035, 0.0080, length(off) / uSize.y);
    float luck = fract(52.9829189 * fract(dot(gl_FragCoord.xy + 5.588 * mod(uTurn, 16.0), vec2(0.06711056, 0.00583715))));
    if (leaf.r < mix(0.45, 0.12 + 0.80 * luck, shut)) discard;
    oBase.x = leaf.g / max(leaf.r, 0.05);
#endif
    int how = vWhich.z < -1.5 ? -1 : int(vTint.y + 0.5);
    float gloss = how == MANTLE ? 0.35 : how == FLESH && vTint.z > 0.999 ? 0.10 : 0.0;
    oFaces = vec4(vWhich.xy, 0.0, vWhich.z);
    oGlow = vec4(moved(vIs, vWas), folded(n));
    oPlace = vec4(vRest, (gloss > 0.0 ? SHINY + 0.45 * gloss : MATTE));
}
