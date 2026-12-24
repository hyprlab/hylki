// The light on the plates smoothed along what it falls on, never over an
// edge: few rays leave it grainy. Then it is put on the things themselves.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform highp sampler2D uLight;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uGlow;
uniform vec2 uDot;       // of the light
uniform int uStep;       // how far apart the samples are; 0 to put it on
uniform float uKeen;     // how much a difference in light counts as an edge
uniform int uFirst;      // 1 the light that brings the glow and the depth

float bright(vec3 c) {
    return sqrt(max(dot(c, vec3(0.35, 0.50, 0.15)), 0.0));
}

void main() {
    vec4 base = textureLod(uBase, vUv, 0.0), faces = textureLod(uFaces, vUv, 0.0);
    vec3 n = normalize(faces.xyz + 1e-5);
    vec3 sum = vec3(0.0);
    float all = 0.0;
    if (uStep == 0) {
        // Up to full size: from the points around that lie on the same thing.
        vec2 at = vUv / uDot - 0.5, cell = floor(at);
        for (int y = -1; y <= 2; y++) {
            for (int x = -1; x <= 2; x++) {
                vec2 q = cell + vec2(x, y);
                vec2 uv = (q + 0.5) * uDot;
                float far = textureLod(uBase, uv, 0.0).a;
                vec3 m = textureLod(uFaces, uv, 0.0).xyz;
                vec2 off = q - at;
                float w = exp(-dot(off, off) * 1.1) * pow(max(dot(n, m), 0.0), 8.0) * exp(-abs(far - base.a) / (0.012 * base.a + 0.004)) + 1e-6 * exp(-dot(off, off));
                sum += textureLod(uLight, uv, 0.0).rgb * w;
                all += w;
            }
        }
        vec4 glow = textureLod(uGlow, vUv, 0.0);
        vec3 light = base.rgb * sum / all;
        oColor = uFirst == 1 ? vec4(light + glow.rgb, base.a) : vec4(light, uFirst == 0 ? faces.a : glow.a);
        return;
    }
    vec3 mid = textureLod(uLight, vUv, 0.0).rgb;
    if (uStep == 1) {
        // A single point brighter than all around it is chance.
        vec3 most = vec3(0.0);
        for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++)
            if (x != 0 || y != 0) most = max(most, textureLod(uLight, vUv + vec2(x, y) * uDot, 0.0).rgb);
        mid = min(mid, most);
    }
    float lit = bright(mid);
    for (int y = -2; y <= 2; y++) {
        for (int x = -2; x <= 2; x++) {
            vec2 off = vec2(x, y), uv = vUv + off * uDot * float(uStep);
            if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) continue;
            float far = textureLod(uBase, uv, 0.0).a;
            vec3 m = textureLod(uFaces, uv, 0.0).xyz, light = textureLod(uLight, uv, 0.0).rgb;
            if (uStep == 1) light = min(light, max(mid * 3.0, vec3(0.05)));
            float w = exp(-dot(off, off) * 0.35) * pow(max(dot(n, m), 0.0), 24.0);
            w *= exp(-abs(far - base.a) / ((0.006 * float(uStep) + 0.004) * base.a + 0.002));
            w *= exp(-abs(bright(light) - lit) * uKeen / (0.12 + lit));
            sum += light * w;
            all += w;
        }
    }
    oColor = vec4(all > 1e-4 ? sum / all : mid, 1.0);
}
