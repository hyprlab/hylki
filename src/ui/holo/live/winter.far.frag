// How far off a thing is, from the eye or from the sun. The ground is drawn
// with it too, as GROUND, and has no needles to look through.
in vec3 vAt;
in vec4 vTint;
uniform float uFlat;
#ifndef GROUND
in vec3 vHere;
#endif

void main() {
#ifndef GROUND
    // Behind the one bough the sun meets there are others these trees do not
    // have, so they hold back more of it than they cover.
    int kind = int(vTint.x);
    if (needled(kind, vTint.yzw, vHere) < 0.45 && (uFlat < 0.5 || kind == SNOW || abs(vTint.y) > 0.92)) discard;
#endif
    float far = uFlat > 0.5 ? from_sun(vAt).z : length(vAt - uEye) / 150.0;
    float z = floor(clamp(far, 0.0, 1.0) * 65535.0), high = floor(z / 256.0);
    oColor = vec4(high / 255.0, (z - high * 256.0) / 255.0, 0.0, 1.0);
}
