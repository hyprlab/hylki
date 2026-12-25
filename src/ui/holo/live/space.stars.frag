// A star: a round of light, with fine spikes on the brightest.
in vec2 vSpot;
in float vLong;
in float vCore;
in float vSpikes;
in vec3 vLight;
out vec4 oColor;

void main() {
    vec2 off = vec2(max(abs(vSpot.x) - vLong, 0.0), vSpot.y) / vCore;
    float d = dot(off, off);
    float light = exp(-1.1 * d);
    if (vSpikes > 0.0) {
        vec2 q = abs(vSpot) / vCore;
        float spike = exp(-q.x * 0.22) * exp(-q.y * q.y * 3.0) + exp(-q.y * 0.22) * exp(-q.x * q.x * 3.0);
        light += vSpikes * (0.22 * spike + 0.05 * exp(-sqrt(d) * 0.35));
    }
    oColor = vec4(vLight * light, 0.0);
}
