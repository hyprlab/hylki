in vec2 vAcross;
in vec4 vKind;
in vec3 vAt;
uniform highp sampler2D uPlace;
uniform highp sampler2DArray uRoof;
uniform vec3 uEye;
uniform float uSecs;
uniform float uBright;
out vec4 oColor;

void main() {
    vec4 place = texelFetch(uPlace, ivec2(gl_FragCoord.xy), 0);
    float far = vKind.w;
    if (place.w > 0.5) {
        float there = length(place.xyz - uEye);
        if (place.z < 0.0) there *= uEye.z / (uEye.z - place.z);
        if (there < far) discard;
    }
    vec3 dir = normalize(vAt - uEye);
    float open = textureLod(uRoof, vec3(roofed(vAt, uSecs), 0.0), 0.0).r, toward = max(dot(dir, SUN), 0.0);
    vec3 sun = sunlight(uBright) * open;
    float left = 1.0 - misty(far, vAt.z);
    if (vKind.x < 1.5) {
        // A drop shows what is behind it upside down, which is the light from
        // above, and the sun when that is behind it.
        float body = smoothstep(1.0, 0.2, abs(vAcross.x)) * smoothstep(1.0, 0.55, abs(vAcross.y));
        float cover = body * vKind.y * (vKind.x > 0.5 ? 0.85 : 0.34) * left;
        vec3 c = beyond(normalize(vec3(-dir.x, dir.y, 0.55)), uBright) * 0.85 + sun * (0.02 + 0.25 * pow(toward, 6.0));
        oColor = vec4(c * cover * (vKind.x > 0.5 ? 0.6 : 1.0), cover);
        return;
    }
    float l = length(vAcross);
    if (l > 1.0) discard;
    float disc = mix(exp(-3.5 * l * l), smoothstep(1.0, 0.88, l) * (0.7 + 0.5 * l * l), vKind.z);
    oColor = vec4((sun * (0.05 + 0.85 * pow(toward, 4.0)) + 0.05) * disc * vKind.y * left, 0.0);
}
