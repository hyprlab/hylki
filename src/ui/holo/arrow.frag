// A solid arrow or cube, its color a mesh of the accounts' colors: points of color
// that wander over it, each blending into those around it.
in vec3 vPos;
in vec3 vNormal;
out vec4 oColor;

uniform float uTime;     // the room's, one round 0 to 1
uniform float uShift;    // so that the two arrows differ
uniform float uLevel;    // 0 at rest, 1 under the pointer
uniform float uPressed;
uniform float uUsable;   // 0 at the end of the stack
uniform int uCount;
uniform vec3 uColors[8];

const float TAU = 6.2831853;
const int POINTS = 7;

vec3 mesh(vec2 at) {
    vec3 sum = vec3(0.0);
    float all = 0.0;
    for (int i = 0; i < POINTS; i++) {
        float k = float(i) + uShift;
        vec2 p = vec2(0.92 * sin(k * 2.399 + 0.6 + 0.9 * sin(TAU * (uTime * (19.0 + 2.0 * float(i)) + k * 0.31))),
                      0.95 * cos(k * 1.731 + 0.9 * cos(TAU * (uTime * (16.0 + 3.0 * float(i)) + k * 0.47))));
        vec3 hue = uColors[i % uCount];
        // Lighter and deeper takes on the same colors, and with few accounts
        // a neighboring hue, or there would be nothing to blend.
        if (uCount < 3 && i % 3 == 2) hue = mix(hue, hue.brg, 0.45);
        if (i % 3 == 1) hue = mix(hue, vec3(1.0), 0.42);
        if (i % 4 == 3) hue *= 0.78;
        vec2 off = at - p;
        float w = 1.0 / pow(dot(off, off) + 0.10, 1.7);
        sum += hue * w;
        all += w;
    }
    return sum / all;
}

void main() {
    vec3 n = normalize(vNormal);
    vec3 key = normalize(vec3(-0.35, 0.75, 0.65));
    vec3 fill = normalize(vec3(0.7, 0.1, 0.5));
    vec3 body = mesh(vPos.xy);
    // Livelier than the mean of its colors, which is grayish.
    float gray = dot(body, vec3(0.30, 0.59, 0.11));
    body = clamp(mix(vec3(gray), body, 1.30 + 0.25 * uLevel), 0.0, 1.0);
    float light = 0.46 + 0.66 * max(dot(n, key), 0.0) + 0.18 * max(dot(n, fill), 0.0);
    vec3 color = body * light * (1.0 + 0.22 * uLevel);
    vec3 half_way = normalize(key + vec3(0.0, 0.0, 1.0));
    float shine = max(dot(n, half_way), 0.0);
    color += 0.30 * pow(shine, 60.0) + 0.10 * pow(shine, 10.0);
    // It turns glassy toward its edges.
    color += body * pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0) * (0.25 + 0.35 * uLevel);
    color *= 1.0 - 0.28 * uPressed;
    float a = mix(0.28, 1.0, uUsable);
    oColor = vec4(min(color, 1.0) * a, a);
}
