// The clouds of gas and dust, seen through step by step: their light, and
// how much of what lies behind they leave.
in vec3 vDir;
out vec4 oColor;

uniform float uSteps;

// Where the clouds are thick: a bank that comes down from the star, and thin
// drifts elsewhere. It stays while the clouds themselves go by.
float bank(vec3 dir) {
    vec2 at = dir.xz / max(dir.y, 0.2);
    vec2 star = uStar.xz / uStar.y;
    vec2 off = at - star;
    // Not along a ruler.
    vec4 bend = block(vec3(at * 0.42, 0.3));
    off += 0.20 * (bend.ba - 0.5);
    float along = dot(off, normalize(vec2(0.42, -1.0))), aside = dot(off, normalize(vec2(1.0, 0.42)));
    float river = exp(-aside * aside / 0.050) * smoothstep(-0.50, 0.05, along) * smoothstep(1.35, 0.35, along);
    float arm = exp(-pow(off.y + 0.12 - 0.30 * off.x, 2.0) / 0.036) * smoothstep(-1.75, -0.2, off.x);
    // Round the star it has blown them away.
    float hole = exp(-dot(off, off) / 0.007);
    return min(0.02 + 0.50 * river + 0.44 * arm, 0.52) - 0.30 * hole;
}

// How thick they are at a place, and how much of that is threads.
vec2 thick(vec3 p, float much, float lod) {
    vec4 slow = textureLod(uBlock, p * 0.0061 + 0.37, lod);
    vec3 q = p * 0.0170 + 0.24 * (slow.agb - 0.5);
    vec4 big = textureLod(uBlock, q, lod);
    q += 0.055 * (big.bar - 0.5);
    float d = 0.70 * big.r + 0.55 * slow.b + much - 1.13;
    // Nothing finer can bring it back from there.
    if (d < -0.34) return vec2(0.0);
    vec4 fine = textureLod(uBlock, q * 3.1, lod);
    vec4 tiny = textureLod(uBlock, q * 8.3 + 0.10 * fine.bar, lod + 0.8);
    // Threads, where two of the soft ones meet.
    float thread = 1.0 - abs(2.0 * fine.b - 1.0);
    thread = thread * thread * 0.7 + 0.5 * (1.0 - abs(2.0 * tiny.a - 1.0)) * thread;
    d += 0.34 * (thread - 0.35) + 0.26 * (fine.g - 0.5) + 0.20 * (tiny.g - 0.5);
    return vec2(clamp(d * 2.3, 0.0, 1.0), thread);
}

void main() {
    vec3 dir = normalize(vDir);
    float much = bank(dir);
    const float NEAR = 16.0, FAR = 118.0;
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
        vec3 at = dir * t, p = at + vec3(0.0, uGone, 0.0);
        vec2 here = thick(p, much, 0.0);
        float d = here.x;
        if (d > 0.003) {
            vec3 to = uStar - at;
            float way = length(to);
            to /= way;
            // What stands between here and the star.
            float shade = 1.2 * thick(p + to * 1.8, much, 0.3).x + 1.3 * thick(p + to * 5.0, much, 0.9).x + 1.6 * thick(p + to * 12.0, much, 1.6).x;
            float reach = 1.0 / (1.0 + way * way / 380.0);
            float lit = exp(-1.7 * shade) * reach;
            float drift = textureLod(uBlock, p * 0.0083, 1.0).b - 0.5;
            float hue = textureLod(uBlock, p * 0.0135 + 0.7, 1.0).a - 0.5;
            // Where it is dim the green goes first, or yellow would look like
            // mud.
            vec3 own = veer(gas(side + 0.26 * drift), 1.2 * hue) * vec3(1.0, mix(0.62, 1.0, smoothstep(0.02, 0.45, lit)), 1.0);
            vec3 other = veer(own, -0.55);
            // Thin gas glows by itself, most in its threads; thick dust only
            // where light falls.
            float thin = 1.0 - smoothstep(0.08, 0.50, d);
            vec3 c = mix(own, other, 0.5 * here.y) * (0.015 + 0.50 * thin * here.y * here.y) * (0.10 + 1.1 * reach);
            c += mix(own * vec3(1.05, 0.85, 1.0), STARLIGHT, 0.55 * smoothstep(0.05, 0.6, lit)) * lit * 4.0;
            c += vec3(0.10, 0.06, 0.26) * 0.045;
            float stops = 1.0 - exp(-d * by * 0.16);
            light += left * stops * c;
            left *= 1.0 - stops;
        }
        t += by;
    }
    oColor = vec4(light, 1.0 - left);
}
