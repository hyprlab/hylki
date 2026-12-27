in vec2 vAcross;
in vec4 vLight;
in vec3 vSort;
uniform highp sampler2D uPlace;
uniform vec3 uEye;
out vec4 oColor;

void main() {
    vec4 place = texelFetch(uPlace, ivec2(gl_FragCoord.xy), 0);
    float left = 1.0;
    if (place.w > 0.5) {
        float gap = length(place.xyz - uEye) - vSort.z;
        if (vSort.x > 1.5) left = smoothstep(-0.02, 0.18, gap);
        else if (gap < -0.02) discard;
    }
    float l = length(vAcross);
    if (l > 1.0) discard;
    // Flakes are flocks of crystals, no two alike; out of focus they are
    // disks.
    float a = atan(vAcross.y, vAcross.x), round_ = 1.0 - 0.10 * (1.0 + sin(3.0 * a + vSort.y)) - 0.06 * (1.0 + sin(5.0 * a + 2.3 * vSort.y));
    float sharp = smoothstep(round_, round_ * 0.45, l), disk = smoothstep(1.0, 0.35, l);
    float body = vSort.x > 1.5 ? exp(-3.2 * l * l) * (1.0 - l * l) : mix(sharp, disk, vSort.x);
    oColor = vLight * body * left;
}
