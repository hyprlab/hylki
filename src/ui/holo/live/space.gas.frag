// The clouds of gas and dust, seen through step by step: their light, and
// how much of what lies behind they leave.
in vec3 vDir;
out vec4 oColor;

uniform float uSteps;
uniform float uDeep;      // how far the eye has flown

// Where the clouds are thick. Banks run along where a slow noise is halfway,
// so that there always are some, but never for long in one place: they wander,
// tear, close up and leave dark sky for the stars. Each of the noises goes its
// own way through the block, or they would come round again. They are drawn
// out along the way that is flown.
float bank(vec3 p) {
    vec2 at = p.xz / 55.0;
    float along = (p.y - 55.0) * 0.0065;
    vec4 bend = block(vec3(at * 0.90 + uSecs * vec2(0.0037, 0.0050), 0.3 - 0.0180 * uSecs + along));
    at += 0.16 * (bend.ba - 0.5);
    float run = block(vec3(at * 0.56 + uSecs * vec2(0.0067, -0.0093), 0.0270 * uSecs + along)).a - 0.5;
    float tear = block(vec3(at * 0.42 + 0.6 - uSecs * vec2(0.0079, -0.0041), 0.5 - 0.0210 * uSecs - along)).b;
    float heap = block(vec3(at * 0.40 + 0.2 + uSecs * vec2(-0.0061, 0.0073), 0.8 + 0.0240 * uSecs - along)).a;
    float banks = exp(-run * run / 0.012) * smoothstep(0.22, 0.62, tear);
    return -0.17 + 0.40 * max(banks, smoothstep(0.62, 0.92, heap));
}

// How thick they are at a place, and how much of that is threads. The large
// shapes and the small ones go through each other along the way that is looked,
// so a cloud turns into another where it is and does not move off.
vec2 thick(vec3 p, float much, float lod) {
    vec4 slow = textureLod(uBlock, p * 0.0061 + 0.37 + uSecs * vec3(0.0009, 0.0060, -0.0007), lod);
    vec3 q = p * 0.0170 - uSecs * vec3(0.0008, 0.0080, -0.0010) + 0.24 * (slow.agb - 0.5);
    vec4 big = textureLod(uBlock, q, lod);
    q += 0.055 * (big.bar - 0.5);
    float d = 0.70 * big.r + 0.55 * slow.b + much - 1.13;
    // Nothing finer can bring it back from there.
    if (d < -0.34) return vec2(0.0);
    vec4 fine = textureLod(uBlock, q * 3.1 + uSecs * vec3(0.0015, 0.0300, 0.0020), lod);
    vec4 tiny = textureLod(uBlock, q * 8.3 + uSecs * vec3(0.0020, 0.0500, -0.0020) + 0.10 * fine.bar, lod + 0.8);
    // Threads, where two of the soft ones meet.
    float thread = 1.0 - abs(2.0 * fine.b - 1.0);
    thread = thread * thread * 0.7 + 0.5 * (1.0 - abs(2.0 * tiny.a - 1.0)) * thread;
    d += 0.34 * (thread - 0.35) + 0.26 * (fine.g - 0.5) + 0.20 * (tiny.g - 0.5);
    return vec2(clamp(d * 2.3, 0.0, 1.0), thread);
}

void main() {
    vec3 dir = normalize(vDir);
    const float NEAR = 16.0, FAR = 118.0;
    // The banks are wide: four looks at them do for the whole way.
    vec3 flown = vec3(0.0, uDeep, 0.0);
    float banks[4];
    for (int i = 0; i < 4; i++) banks[i] = bank(dir * mix(NEAR, FAR, float(i) / 3.0) + flown);
    float by = (FAR - NEAR) / uSteps;
    // The sixteen pixels of a square each start elsewhere; space.even.frag
    // puts them together again.
    ivec2 cell = ivec2(gl_FragCoord.xy) & 3;
    int a = cell.x ^ cell.y;
    int order = ((a & 1) << 3) | ((cell.y & 1) << 2) | (a & 2) | (cell.y >> 1);
    float t = NEAR + by * (float(order) + 0.5) / 16.0;
    vec3 light = vec3(0.0);
    float left = 1.0;
    float side = side_of(dir);
    for (int i = 0; i < 64; i++) {
        if (float(i) >= uSteps || left < 0.02) break;
        vec3 p = dir * t + flown;
        float part = clamp((t - NEAR) / (FAR - NEAR), 0.0, 0.999) * 3.0;
        float much = mix(banks[int(part)], banks[int(part) + 1], fract(part));
        vec2 here = thick(p, much, 0.0);
        float d = here.x;
        if (d > 0.003) {
            vec3 to = uLamp - dir * t;
            float way = length(to);
            to /= way;
            // What stands between here and the light.
            float shade = 1.2 * thick(p + to * 1.8, much, 0.3).x + 1.3 * thick(p + to * 5.0, much, 0.9).x + 1.6 * thick(p + to * 12.0, much, 1.6).x;
            float reach = 1.0 / (1.0 + way * way / 1500.0);
            float lit = exp(-1.7 * shade) * reach;
            float drift = textureLod(uBlock, p * 0.0083 + vec3(0.0, 0.0090 * uSecs, 0.0), 1.0).b - 0.5;
            float hue = textureLod(uBlock, p * 0.0135 + 0.7 - vec3(0.0, 0.0130 * uSecs, 0.0), 1.0).a - 0.5;
            // Where it is dim the green goes first, or yellow would look like
            // mud.
            vec3 own = veer(gas(side + 0.55 * drift), 1.2 * hue) * vec3(1.0, mix(0.62, 1.0, smoothstep(0.02, 0.45, lit)), 1.0);
            vec3 other = veer(own, -0.55);
            // Thin gas glows by itself, most in its threads; thick dust only
            // where light falls.
            float thin = 1.0 - smoothstep(0.08, 0.50, d);
            vec3 c = mix(own, other, 0.5 * here.y) * (0.015 + 0.85 * thin * here.y * here.y) * (0.35 + 0.8 * reach);
            c += mix(own * vec3(1.05, 0.85, 1.0), LAMPLIGHT, 0.30 * smoothstep(0.10, 0.7, lit)) * lit * 1.8;
            c += vec3(0.10, 0.06, 0.26) * 0.045;
            float stops = 1.0 - exp(-d * by * 0.11);
            light += left * stops * c;
            left *= 1.0 - stops;
        }
        t += by;
    }
    oColor = vec4(light, 1.0 - left);
}
