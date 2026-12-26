in vec2 vAcross;
in vec4 vKind;
uniform highp sampler2D uPlace;
uniform vec3 uEye;
out vec4 oColor;

void main() {
    float l = length(vAcross);
    if (l > 1.0) discard;
    vec4 place = texelFetch(uPlace, ivec2(gl_FragCoord.xy), 0);
    if (place.w > 0.5 && place.w < 2.9 && length(place.xyz - uEye) < vKind.w) discard;
    if (vKind.z > 0.5) {
        // A bubble mirrors at its rim, and has the sun in it twice.
        float z = sqrt(max(1.0 - l * l, 0.0)), rim = pow(max(1.0 - z, 0.0), 1.6);
        vec3 n = vec3(vAcross.x, -z, vAcross.y);
        float shine = smoothstep(0.24, 0.08, length(vAcross - vec2(0.26, 0.46))) + 0.5 * smoothstep(0.16, 0.05, length(vAcross - vec2(-0.30, -0.48)));
        float cover = (0.10 + 0.75 * rim) * smoothstep(1.0, 0.94, l);
        vec3 c = open_water(normalize(vec3(n.x, 0.5, n.z + 0.35)), uEye.z) * 1.5 + 5.0 * shine;
        oColor = vec4(through_water(c, vec3(0.0, 1.0, 0.0), vKind.w, uEye.z) * cover + 2.0 * shine * cover, cover);
        return;
    }
    // In focus a speck, out of it a disc with an edge.
    float disc = mix(exp(-3.5 * l * l), smoothstep(1.0, 0.90, l) * (0.70 + 0.55 * l * l), vKind.x);
    vec3 c = vec3(1.6, 2.6, 2.6) * exp(-0.12 * vKind.w) * disc * vKind.y;
    oColor = vec4(c, 0.0);
}
