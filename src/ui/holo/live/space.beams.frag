// The beams between the clouds: from every point toward the star, how much
// of its light gets through.
in vec3 vDir;
in vec2 vUv;
out vec4 oColor;

uniform highp sampler2D uGas;
uniform vec2 uSun;       // where the star is in the picture, 0 to 1
uniform float uWide;     // how much wider the picture is than high

// Soft noise round the circle, without a seam.
float round_(float u, float cells, float turns) {
    float x = u * cells + turns * uSecs;
    float i = floor(x), f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(hash(vec2(mod(i, cells), cells)), hash(vec2(mod(i + 1.0, cells), cells)), f);
}

void main() {
    vec2 off = (uSun - vUv) * vec2(uWide, 1.0);
    float far = length(off);
    float sum = 0.0, all = 0.0;
    float start = dither(gl_FragCoord.xy);
    for (int i = 0; i < 28; i++) {
        float s = (float(i) + start) / 28.0;
        vec2 at = vUv + (uSun - vUv) * s;
        float weight = 0.25 + s;
        sum += weight * (1.0 - textureLod(uGas, clamp(at, 0.0, 1.0), 0.0).a);
        all += weight;
    }
    float through = smoothstep(0.30, 0.95, sum / all);
    // Two fans turning against each other: where they meet a beam lights
    // up, travels a little and goes out.
    float u = atan(-off.y, -off.x) / TAU + 0.5;
    float broad = round_(u, 34.0, 0.045) * round_(u, 23.0, -0.06);
    float fine = round_(u, 110.0, -0.05) * round_(u, 73.0, 0.07);
    float beam = 0.75 * smoothstep(0.20, 0.80, broad) + 0.45 * smoothstep(0.35, 0.90, fine);
    vec3 hue = mix(gas(side_of(normalize(vDir)) + 0.12), STARLIGHT, 0.45);
    float dies = exp(-far * 1.55) * smoothstep(0.02, 0.16, far);
    oColor = vec4(hue * through * beam * dies, 1.0);
}
