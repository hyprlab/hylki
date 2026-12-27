// The sun in the frosty air, seen from the side: step by step along each
// line of sight, how much of it gets past the trees there.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler3D uBlock;
uniform vec3 uEye;
uniform float uSecs;
uniform float uTurn;
uniform float uBright;
out vec4 oColor;

void main() {
    vec4 place = texelFetch(uPlace, ivec2(vUv * vec2(textureSize(uPlace, 0))), 0);
    vec3 dir = normalize(vDir);
    float far = min(place.w < 0.5 ? 60.0 : length(place.xyz - uEye), 60.0);
    if (dir.z < 0.0) far = min(far, -uEye.z / dir.z);
    const int STEPS = 30;
    float shift = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + uTurn * 0.61803399);
    float sum = 0.0, was = 0.0;
    for (int i = 0; i < STEPS; i++) {
        float t = (float(i) + shift) / float(STEPS), d = far * t * (0.40 + 0.60 * t), wide = max(d - was, 0.0);
        was = d;
        vec3 p = uEye + dir * d;
        // It drifts, and lies thicker in the hollows.
        float wisp = 0.40 + 1.2 * smoothstep(0.30, 0.75, textureLod(uBlock, p * vec3(0.055, 0.055, 0.12) + vec3(0.007, -0.004, 0.002) * uSecs, 0.0).b);
        sum += sunny(p) * wisp * exp(-max(p.z, 0.0) / 14.0) * exp(-pow(d / 44.0, 1.4)) * wide * smoothstep(0.5, 9.0, d);
    }
    float toward = max(dot(dir, SUN), 0.0);
    float phase = 0.0002 + 0.0011 * pow(toward, 3.0) + 0.0034 * pow(toward, 16.0);
    oColor = vec4(SUNBEAM * uBright * sum * phase, 1.0);
}
