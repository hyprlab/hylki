in vec3 vPos;
in vec3 vNormal;
out vec4 oColor;

uniform float uLevel;    // 0 at rest, 1 under the pointer
uniform float uPressed;
uniform float uUsable;   // 0 at the end of the stack
uniform int uCount;
uniform vec3 uColors[8];

vec3 account(float t) {
    float n = float(uCount);
    float at = clamp(t, 0.0, 0.9999) * max(n - 1.0, 1.0);
    int i = int(floor(at)) % uCount;
    int j = (i + 1) % uCount;
    return mix(uColors[i], uColors[j], smoothstep(0.0, 1.0, fract(at)));
}

void main() {
    vec3 n = normalize(vNormal);
    vec3 key = normalize(vec3(-0.35, 0.75, 0.65));
    vec3 fill = normalize(vec3(0.7, 0.1, 0.5));
    vec3 hue = account(vPos.x * 0.5 + 0.5);
    vec3 body = mix(vec3(0.80, 0.82, 0.86), hue, 0.22 + 0.68 * uLevel);
    float light = 0.34 + 0.72 * max(dot(n, key), 0.0) + 0.20 * max(dot(n, fill), 0.0);
    vec3 color = body * light;
    vec3 half_way = normalize(key + vec3(0.0, 0.0, 1.0));
    color += pow(max(dot(n, half_way), 0.0), 48.0) * 0.85;
    // Light caught at the rim, in the accounts' colors.
    float rim = pow(1.0 - clamp(abs(n.z), 0.0, 1.0), 2.5);
    color += hue * rim * (0.45 + 0.6 * uLevel);
    color *= 1.0 - 0.28 * uPressed;
    float a = mix(0.28, 1.0, uUsable);
    oColor = vec4(color * a, a);
}
