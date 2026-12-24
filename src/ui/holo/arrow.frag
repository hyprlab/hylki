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
uniform int uKind;       // 0 an arrow or a cube, 1 the switch's tray, 2 its ball
uniform float uDusk;     // the switch: 0 light sheets, 1 dark ones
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

// Sunken marks on the tray's floor, for the end the ball is not at.
float marks(vec2 at) {
    vec2 sun = at + vec2(0.52, 0.0);
    float r = length(sun), soft = fwidth(r) + 1e-4;
    float ray = abs(fract(atan(sun.y, sun.x) / TAU * 8.0 + 0.5) - 0.5) * TAU / 8.0 * r;
    float rays = smoothstep(soft, -soft, ray - 0.017) * smoothstep(-soft, soft, r - 0.135) * smoothstep(soft, -soft, r - 0.195);
    float day = max(smoothstep(soft, -soft, r - 0.095), rays) * uDusk;
    vec2 moon = at - vec2(0.52, 0.0);
    float cut = length(moon - vec2(0.075, 0.055));
    float night = smoothstep(soft, -soft, length(moon) - 0.155) * smoothstep(-soft, soft, cut - 0.135) * (1.0 - uDusk);
    return max(day, night);
}

float hash(vec3 p) {
    return fract(sin(dot(p, vec3(12.99, 78.23, 37.72))) * 43758.55);
}

float cloud(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec4 low = vec4(hash(i), hash(i + vec3(1, 0, 0)), hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)));
    vec4 high = vec4(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)));
    vec4 m = mix(low, high, f.z);
    return mix(mix(m.x, m.y, f.x), mix(m.z, m.w, f.x), f.y);
}

// How bright the moon's ground is at a place on it, by the face it turns to
// the reader: broad dark seas with ragged shores that run into each other,
// and one young crater whose rays reach far over the rest. Round pits of one
// size made a bowling ball of it.
float moonscape(vec3 p) {
    vec3 face = vec3(-p.x, dot(p, vec3(0.0, 0.70, -0.72)), dot(p, vec3(0.0, -0.72, -0.70)));
    vec3 shore = vec3(cloud(face * 3.3 + 7.0), cloud(face * 3.3 + 19.0), cloud(face * 3.3 + 31.0)) - 0.5;
    shore += 0.5 * (vec3(cloud(face * 8.0 + 3.0), cloud(face * 8.0 + 13.0), cloud(face * 8.0 + 23.0)) - 0.5);
    vec3 at = normalize(face + 0.24 * shore);
    vec4 seas[8] = vec4[8](vec4(-0.30, 0.52, 0.80, 0.40), vec4(0.24, 0.46, 0.85, 0.27), vec4(0.44, 0.14, 0.88, 0.31),
                           vec4(-0.66, 0.12, 0.74, 0.42), vec4(-0.26, -0.26, 0.93, 0.27), vec4(0.66, -0.12, 0.74, 0.19),
                           vec4(0.78, 0.36, 0.52, 0.15), vec4(-0.55, -0.40, 0.73, 0.17));
    float dry = 1.0;
    for (int i = 0; i < 8; i++) {
        float r = distance(at, normalize(seas[i].xyz)) / seas[i].w;
        dry *= 1.0 - 0.72 * (1.0 - smoothstep(0.45, 1.20, r));
    }
    float ground = mix(0.60, 0.98, dry) * (0.92 + 0.16 * cloud(face * 11.0));
    vec3 young = normalize(vec3(0.08, -0.56, 0.82));
    vec3 off = face - young;
    float r = length(off), round_ = atan(off.y, off.x);
    float rays = pow(0.5 + 0.5 * sin(round_ * 7.0 + 2.0 * sin(round_ * 3.0)), 3.0) * exp(-r * 3.2);
    return ground + 0.30 * rays + 0.34 * exp(-r * r * 70.0);
}

// The ball: a sun that gives light itself, and on its far side a moon that
// only takes it. Half a turn brings the other half up, and at either end the
// rest follows.
vec3 orb(vec3 n, vec3 key) {
    vec3 p = normalize(vPos);
    float moon = smoothstep(-0.30, 0.30, -p.z + (uDusk * 2.0 - 1.0) * 1.35);
    float t = TAU * uTime * 24.0;
    float boil = cloud(p * 4.0 + vec3(sin(t), cos(t), sin(t + 2.0)) * 0.7) * 0.6 + cloud(p * 9.0 - vec3(cos(t), sin(t), 0.0)) * 0.4;
    vec3 sun = mix(vec3(1.0, 0.55, 0.10), vec3(1.0, 0.90, 0.46), 0.25 + 0.75 * boil);
    sun *= 0.80 + 0.26 * max(dot(n, key), 0.0);
    sun += vec3(1.0, 0.55, 0.16) * pow(1.0 - clamp(n.z, 0.0, 1.0), 2.0) * 0.5;
    float ground = moonscape(p);
    vec3 stone = mix(vec3(0.90, 0.93, 1.0), vec3(1.0, 0.985, 0.95), smoothstep(0.55, 0.95, ground)) * ground;
    vec3 night = stone * (0.32 + 0.84 * max(dot(n, normalize(key + vec3(0.25, 0.0, 0.0))), 0.0));
    night += vec3(0.45, 0.58, 1.0) * pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0) * 0.45;
    return mix(sun, night, moon) * (1.0 + 0.10 * uLevel);
}

void main() {
    vec3 n = normalize(vNormal);
    vec3 key = normalize(vec3(-0.35, 0.75, 0.65));
    vec3 fill = normalize(vec3(0.7, 0.1, 0.5));
    if (uKind == 2) {
        oColor = vec4(min(orb(n, key) * (1.0 - 0.18 * uPressed), 1.0), 1.0);
        return;
    }
    vec3 body = mesh(vPos.xy);
    // Livelier than the mean of its colors, which is grayish.
    float gray = dot(body, vec3(0.30, 0.59, 0.11));
    body = clamp(mix(vec3(gray), body, 1.30 + 0.25 * uLevel), 0.0, 1.0);
    float light = 0.46 + 0.66 * max(dot(n, key), 0.0) + 0.18 * max(dot(n, fill), 0.0);
    vec3 color = body * light * (1.0 + 0.10 * uLevel);
    vec3 half_way = normalize(key + vec3(0.0, 0.0, 1.0));
    float shine = max(dot(n, half_way), 0.0);
    color += 0.30 * pow(shine, 60.0) + 0.10 * pow(shine, 10.0);
    // It turns glassy toward its edges.
    color += body * pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0) * (0.25 + 0.35 * uLevel);
    color *= 1.0 - 0.28 * uPressed;
    if (uKind == 1) {
        // The hollow is in shade, but for the light the sun gives there.
        float low = smoothstep(0.13, 0.0, vPos.z) * step(length(vec2(max(abs(vPos.x) - 0.52, 0.0), vPos.y)), 0.33);
        vec2 end = vec2(0.52 * (uDusk * 2.0 - 1.0), 0.0);
        float near = exp(-dot(vPos.xy - end, vPos.xy - end) * 5.0);
        color *= 1.0 - low * (0.55 + 0.25 * uDusk);
        color += mix(vec3(1.0, 0.62, 0.22) * 0.55, vec3(0.45, 0.55, 0.95) * 0.16, uDusk) * near * low;
        color = mix(color, vec3(1.0), marks(vPos.xy) * low * 0.85);
    }
    float a = mix(0.28, 1.0, uUsable);
    oColor = vec4(min(color, 1.0) * a, a);
}
