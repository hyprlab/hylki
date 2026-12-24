// The room behind the sheets: the window's ground giving way to the dark,
// lit by the accounts' colors, with beams of light that turn slowly round
// the point the depth ends in and stars that drift past, faster as the
// stack is walked through. All that moves by the room's own time comes back
// to its beginning at 1, so the time can start over unseen.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform vec4 uRoom;
uniform vec2 uVanish;
uniform vec3 uGround;
uniform vec3 uDark;
uniform float uDim;      // 0 the window's own ground, 1 the room
uniform float uTime;     // one round, 0 to 1
uniform float uTravel;
uniform float uRush;     // how fast the stack is moving
uniform float uBackdrop; // 1 stars and lights, 0 a plain dark room
uniform int uCount;
uniform vec3 uColors[8];

const float TAU = 6.2831853;
const int SHELLS = 7;
// How many shells of stars go by in one round.
const float PASSING = 17.0;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec3 account(float t) {
    float n = float(uCount);
    float at = fract(t) * n;
    int i = int(floor(at)) % uCount;
    int j = (i + 1) % uCount;
    return mix(uColors[i], uColors[j], smoothstep(0.0, 1.0, fract(at)));
}

// Soft noise round the circle, without a seam, turned `turns` times a round.
float round_noise(float u, float cells, float turns) {
    float x = u * cells + cells * turns * uTime;
    float i = floor(x), f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(hash(vec2(mod(i, cells), cells)), hash(vec2(mod(i + 1.0, cells), cells)), f);
}

vec3 lights(vec2 win) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        if (i >= uCount) break;
        float k = float(i);
        float turn = (k + 0.5) / float(uCount);
        // Each sways and swells in its own time.
        float a = 3.14159 * (0.04 + 0.92 * turn) + 0.10 * sin(uTravel * 0.7 + k * 2.1)
                + 0.13 * sin(TAU * (uTime * (11.0 + 2.0 * k) + k * 0.37));
        float wide = 0.44 + 0.05 * sin(TAU * (uTime * (8.0 + 3.0 * k) + k * 0.61));
        vec2 c = uVanish + vec2(-cos(a) * wide * uRoom.x, 0.10 * uRoom.y + sin(a) * 0.38 * uRoom.y);
        vec2 off = (win - c) / vec2(0.34 * uRoom.x, 0.46 * uRoom.y);
        float swell = 0.85 + 0.15 * sin(TAU * (uTime * (14.0 + k) + k * 0.23));
        sum += uColors[i] * 0.24 * swell * exp(-2.4 * dot(off, off));
    }
    return sum;
}

vec3 beams(vec2 from, float far) {
    float u = atan(from.y, from.x) / TAU + 0.5;
    // Two fans turning against each other: where they meet a beam lights
    // up, travels a little and goes out.
    float broad = round_noise(u, 26.0, 2.0) * round_noise(u, 17.0, -3.0);
    float fine = round_noise(u, 90.0, -2.0) * round_noise(u, 61.0, 3.0);
    float beam = 0.75 * smoothstep(0.24, 0.85, broad) + 0.55 * smoothstep(0.42, 0.95, fine);
    return account(u * 2.0 + 3.0 * uTime) * beam
         * smoothstep(0.02, 0.42, far) * (1.0 - 0.45 * far) * (0.17 + 0.30 * uRush);
}

vec3 stars(vec2 from) {
    vec3 sum = vec3(0.0);
    for (int s = 0; s < SHELLS; s++) {
        float p = float(s) / float(SHELLS) + uTime * PASSING + uTravel * 0.10;
        // How near the shell has come; each time round it is another sky.
        float near = fract(p);
        float sky = mod(floor(p), PASSING);
        float cells = mix(1.0, 0.10, near) * 17.0;
        float px = uRoom.y / cells;
        vec2 at = from / px;
        vec2 id = floor(at) + vec2(float(s) * 17.0 + sky * 31.0, sky * 7.0);
        float r = hash(id * 0.731 + 3.1);
        if (r < 0.80) continue;
        float a = hash(id + 1.7), b = hash(id + 9.2), c = hash(id + 4.4);
        vec2 off = (fract(at) - vec2(0.22 + 0.56 * a, 0.22 + 0.56 * b)) * px;
        // Drawn out along its way, the more so the nearer and the faster.
        vec2 way = normalize(from - off + 0.001);
        float along = dot(off, way);
        float across = length(off - along * way);
        float size = mix(0.75, 1.75, near) * (0.65 + 0.7 * c);
        float stretch = 1.0 + near * (1.6 + 26.0 * uRush);
        float d = length(vec2(along / stretch, across)) / size;
        float twinkle = 0.78 + 0.22 * sin(TAU * (uTime * floor(90.0 + 160.0 * b) + a));
        sum += mix(vec3(1.0), account(r * 7.0), 0.45) * exp(-1.3 * d * d) * twinkle
             * (0.35 + 0.65 * c) * smoothstep(0.0, 0.22, near) * smoothstep(1.0, 0.82, near);
    }
    return sum;
}

void main() {
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    vec2 from = win - uVanish;
    float far = length(from) / length(uRoom.xy);

    vec3 room = uDark * (1.0 - 0.45 * far);
    if (uBackdrop > 0.0 && uDim > 0.0) {
        room += uBackdrop * (lights(win) + beams(from, far) + 0.85 * stars(from));
    }
    vec3 color = mix(uGround, room, uDim);
    // Slow gradients band in eight bits without it.
    color += (hash(gl_FragCoord.xy * 0.713) - 0.5) / 255.0 * uDim;
    oColor = vec4(color, 1.0);
}
