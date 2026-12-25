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
    if (needled(int(vTint.x), vTint.yzw, vHere) < 0.45) discard;
#endif
    float far = uFlat > 0.5 ? from_sun(vAt).z : length(vAt - uEye) / 150.0;
    float z = floor(clamp(far, 0.0, 1.0) * 65535.0), high = floor(z / 256.0);
    oColor = vec4(high / 255.0, (z - high * 256.0) / 255.0, 0.0, 1.0);
}
