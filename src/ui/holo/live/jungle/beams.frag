// The sun in the mist, seen from the side: step by step along each line of
// sight, what the roof lets through there and nothing stands before.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uPlace;
uniform highp sampler2D uShade;
uniform highp sampler2DArray uRoof;
uniform highp sampler3D uBlock;
uniform mat4 uFromSun;
uniform vec3 uEye;
uniform float uSecs;
uniform float uTurn;
uniform float uBright;
uniform float uRain;
out vec4 oColor;

void main() {
    vec4 place = texelFetch(uPlace, ivec2(vUv * vec2(textureSize(uPlace, 0))), 0);
    vec3 dir = normalize(vDir);
    float far = min(place.w < 0.5 ? 34.0 : length(place.xyz - uEye), 34.0);
    if (dir.z < 0.0) far = min(far, -uEye.z / dir.z);
    const int STEPS = 26;
    float shift = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + uTurn * 0.61803399);
    float sum = 0.0, was = 0.0;
    for (int i = 0; i < STEPS; i++) {
        float t = (float(i) + shift) / float(STEPS), d = far * t * (0.40 + 0.60 * t), wide = max(d - was, 0.0);
        was = d;
        vec3 p = uEye + dir * d;
        float open = textureLod(uRoof, vec3(roofed(p, uSecs), 0.0), 1.0).r;
        vec4 at = uFromSun * vec4(p, 1.0);
        float up = textureLod(uShade, at.xy * 0.5 + 0.5, 0.0).r;
        float free_ = any(greaterThan(abs(at.xy), vec2(1.0))) || up <= p.z + 0.06 ? 1.0 : 0.0;
        // Wisps drift through it.
        float wisp = 0.35 + 1.3 * smoothstep(0.30, 0.75, textureLod(uBlock, p * vec3(0.075, 0.075, 0.13) + vec3(0.008, -0.013, 0.004) * uSecs, 0.0).b);
        sum += open * free_ * wisp * exp(-pow(d / 24.0, 1.4)) * wide;
    }
    float toward = max(dot(dir, SUN), 0.0);
    // Drops throw most of it on ahead.
    float phase = 0.0010 + 0.0042 * pow(toward, 2.0) + 0.0100 * pow(toward, 9.0);
    oColor = vec4(sunlight(uBright) * vec3(1.0, 0.99, 0.90) * sum * phase, 1.0);
}
