// Light on its way down, seen from the side: step by step along each line of
// sight, what the waves let through there and nothing stands before.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uNet;
uniform highp sampler2D uShade;
uniform mat4 uFromSun;
uniform vec3 uEye;
uniform float uTurn;
out vec4 oColor;

void main() {
    vec4 place = texelFetch(uPlace, ivec2(vUv * vec2(textureSize(uPlace, 0))), 0);
    vec3 dir = normalize(vDir);
    float far = place.w < 0.5 ? 34.0 : length(place.xyz - uEye);
    if (dir.z > 0.0) far = min(far, -uEye.z / dir.z);
    far = min(far, 34.0);
    const int STEPS = 28;
    float shift = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + uTurn * 0.61803399);
    vec3 sum = vec3(0.0);
    float was = 0.0;
    for (int i = 0; i < STEPS; i++) {
        // Finer near by.
        float t = (float(i) + shift) / float(STEPS), d = far * t * (0.35 + 0.65 * t), wide = max(d - was, 0.0);
        was = d;
        vec3 p = uEye + dir * d;
        vec2 q = p.xy - SUN.xy / SUN.z * p.z;
        float net = textureLod(uNet, q / TILE, 3.2).g;
        // Only the bright ones stand out as beams.
        net = max(net - 0.55, 0.0);
        net = net * net * 0.80;
        vec4 at = uFromSun * vec4(p, 1.0);
        float up = textureLod(uShade, at.xy * 0.5 + 0.5, 0.0).r;
        float free_ = any(greaterThan(abs(at.xy), vec2(1.0))) || up <= p.z + 0.06 ? 1.0 : 0.0;
        sum += sunlight(p.z) * vec3(0.45, 0.95, 1.0) * net * free_ * left_after(d) * wide;
    }
    float toward = max(dot(dir, SUN), 0.0);
    // Water throws most of it on ahead.
    float phase = 0.0008 + 0.0030 * pow(toward, 3.0) + 0.011 * pow(toward, 14.0);
    oColor = vec4(sum * phase, 1.0);
}
