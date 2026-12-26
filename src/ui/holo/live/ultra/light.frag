// The light, now that it is known what gets to each point: the sun through
// the waves, what comes from all around, a lamp by the eye, and the water
// between.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform highp sampler2D uNet;
uniform vec3 uEye;
out vec4 oColor;

const float PI = 3.14159265;

vec3 gathered(vec3 p, float far) {
    vec2 q = p.xy - SUN.xy / SUN.z * p.z;
    // Sharpest where the waves bring it together.
    float soft = abs(-p.z - 6.5) * 0.35 + log2(1.0 + far * 0.10);
    return textureLod(uNet, q / TILE, soft).rgb;
}

// The sky through the surface, where it can be seen through it.
vec3 surface(vec3 dir, vec3 n, vec3 mirrored, vec2 p) {
    float c = clamp(-dot(dir, -n) * -1.0, 0.0, 1.0);
    float s2 = 1.7777 * (1.0 - c * c);
    if (s2 >= 1.0) return mirrored;
    float t = sqrt(1.0 - s2);
    float a = (1.3333 * c - t) / (1.3333 * c + t), b = (c - 1.3333 * t) / (c + 1.3333 * t);
    float back = 0.5 * (a * a + b * b);
    vec3 out_ = normalize(1.3333 * dir - (1.3333 * c - t) * n);
    vec3 sun = normalize(vec3(SUN.xy * 1.3333, sqrt(1.0 - dot(SUN.xy, SUN.xy) * 1.7777)));
    float toward = max(dot(out_, sun), 0.0);
    vec3 sky = mix(vec3(1.10, 1.75, 2.10), vec3(0.55, 1.20, 2.00), smoothstep(0.0, 0.9, out_.z));
    sky += vec3(1.6, 1.5, 1.2) * pow(toward, 6.0) + vec3(9.0, 8.6, 7.6) * pow(toward, 90.0) + vec3(60.0) * smoothstep(0.9988, 0.9996, toward);
    return mix(sky, mirrored, back);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    vec3 dir = normalize(vDir);
    if (place.w < 0.5) {
        oColor = vec4(open_water(dir, uEye.z), 1.0);
        return;
    }
    vec4 faces = texelFetch(uFaces, at, 0), base = texelFetch(uBase, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 n = normalize(faces.xyz), off = place.xyz - uEye;
    float far = length(off);
    if (place.w > 2.5) {
        vec3 c = surface(dir, n, sun.gba, place.xy);
        oColor = vec4(through_water(c, dir, far, uEye.z), 1.0);
        return;
    }
    dir = off / far;
    float open = faces.a, gloss = max(place.w - SHINY, 0.0) / 0.45;
    vec3 net = gathered(place.xyz, far);
    vec3 beam = sunlight(place.z) * net * sun.r;
    float to = dot(n, SUN);
    // Skins let light in at one place and out beside it: the red goes
    // farthest, so shadows end in a warm seam.
    float in_ = base.a;
    vec3 wrap = 0.05 + in_ * vec3(0.45, 0.28, 0.22);
    vec3 front = clamp((to + wrap) / (1.0 + wrap), 0.0, 1.0);
    vec3 lit = beam * (front * (1.0 - 0.45 * in_) + in_ * 0.75 * max(-to, 0.0) * (0.5 + 0.5 * base.rgb)) / PI;
    // What comes from all sides, less in every pit; it has been thrown about
    // among things of the same color there.
    vec3 ao = pow(vec3(max(open, 0.0)), 1.0 / (1.0 + 0.9 * base.rgb));
    lit += light.rgb * ao * (1.35 + 0.45 * in_);
    // Whoever takes the picture has a lamp: near by there is light for all
    // colors.
    float toward = max(-dot(n, dir), 0.0);
    vec3 lamp = vec3(4.60, 3.10, 2.35) * exp(-far * vec3(0.13, 0.08, 0.07)) * smoothstep(0.0, 0.6, light.a) / (1.0 + 0.030 * far * far);
    lit += lamp * (0.18 + 0.82 * toward) * (0.35 + 0.65 * open) * (1.0 + 0.5 * in_) / PI * 1.5;
    vec3 c = base.rgb * lit;
    if (gloss > 0.0) {
        float skim = pow(max(1.0 - toward, 0.0), 5.0);
        vec3 plates = mix(vec3(0.045), 0.20 + 0.80 * base.rgb / (max(base.r, max(base.g, base.b)) + 0.15), gloss * 0.55);
        vec3 half_ = normalize(SUN - dir);
        float shine = pow(max(dot(n, half_), 0.0), 60.0) * 6.0;
        float flash = pow(max(dot(n, normalize(-dir + vec3(0.0, 0.0, 0.15))), 0.0), 220.0) * 5.0;
        c = c * (1.0 - 0.35 * gloss) + (plates + (1.0 - plates) * skim) * (sun.gba * (0.30 + 0.70 * gloss) + beam * shine / PI * gloss + lamp * flash * gloss);
    }
    oColor = vec4(through_water(c, dir, far, uEye.z), 1.0);
}
