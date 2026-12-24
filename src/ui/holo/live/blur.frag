// Out of focus, one way at a time.
in vec2 vUv;
out vec4 oColor;
uniform sampler2D uFrom;
uniform vec2 uWay;

void main() {
    vec3 sum = vec3(0.0);
    float all = 0.0;
    for (int i = -6; i <= 6; i++) {
        float w = exp(-float(i * i) / 14.0);
        vec3 c = textureLod(uFrom, vUv + uWay * float(i), 0.0).rgb;
        sum += c * c * w;
        all += w;
    }
    oColor = vec4(sqrt(sum / all), 1.0);
}
