// How much light gets down past what stands above a place, from a picture of
// the heights seen from above. The scene says where the light comes from, as
// LIGHT, and where the heights begin, as LOW.
uniform highp sampler2D uShade;
uniform vec4 uShaded;

float sun_at(vec3 p) {
    // The ring of samples is turned by a slow noise that goes with the place:
    // from one point of the picture to the next it would show as grain.
    float sum = 0.0, turn_ = block(p * 0.35).b * 3.0;
    for (int i = 0; i < 14; i++) {
        float n = float(i), r = 0.04 + 0.078 * n;
        vec2 q = p.xy + LIGHT.xy / LIGHT.z * r * 1.1 + r * 0.8 * vec2(cos(turn_ + n * 2.4), sin(turn_ + n * 2.4));
        vec2 h = textureLod(uShade, (q - uShaded.xy) / uShaded.zw, 0.0).rg;
        float z = (h.r * 255.0 * 256.0 + h.g * 255.0) / 65535.0 * 16.0 + LOW;
        sum += smoothstep(0.75, 0.06, z - p.z);
    }
    return sum / 14.0;
}
