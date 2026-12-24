// The room behind the sheets: the window's ground giving way to the dark,
// lit by the accounts' colors, with motes of dust that stream past as the
// stack is walked through. It moves only with uTravel, so a stack at rest
// draws nothing.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform vec4 uRoom;
uniform vec2 uVanish;
uniform vec3 uGround;
uniform vec3 uDark;
uniform float uDim;      // 0 the window's own ground, 1 the room
uniform float uTravel;
uniform float uRush;     // how fast the stack is moving
uniform int uCount;
uniform vec3 uColors[8];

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

void main() {
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    vec2 from = win - uVanish;
    float reach = length(uRoom.xy);
    float far = length(from) / reach;
    float angle = atan(from.y, from.x);

    vec3 room = uDark * (1.0 - 0.45 * far);
    // One soft light per account, fanned out from where the depth ends.
    for (int i = 0; i < 8; i++) {
        if (i >= uCount) break;
        float turn = (float(i) + 0.5) / float(uCount);
        float a = 3.14159 * (0.04 + 0.92 * turn) + 0.10 * sin(uTravel * 0.7 + float(i) * 2.1);
        vec2 c = uVanish + vec2(-cos(a) * 0.46 * uRoom.x, 0.10 * uRoom.y + sin(a) * 0.38 * uRoom.y);
        vec2 off = (win - c) / vec2(0.34 * uRoom.x, 0.46 * uRoom.y);
        room += uColors[i] * 0.24 * exp(-2.4 * dot(off, off));
    }
    // Faint rays along the lines of depth.
    float ray = hash(vec2(floor(angle * 46.0), 3.0));
    float across = abs(fract(angle * 46.0) - 0.5) * 2.0;
    room += account(ray) * smoothstep(0.80, 1.0, ray) * (1.0 - across * across)
          * smoothstep(0.03, 0.5, far) * (0.035 + 0.22 * uRush);

    // Dust, in shells of depth that slide outward as the stack moves.
    for (int s = 0; s < 3; s++) {
        float depth = fract(float(s) / 3.0 - uTravel * 0.11);
        float scale = mix(2.4, 0.32, depth);
        vec2 cell = from / uRoom.y * scale * 26.0 + float(s) * 17.0;
        vec2 id = floor(cell);
        float r = hash(id + float(s) * 7.0);
        vec2 mote = fract(cell) - vec2(0.25 + 0.5 * hash(id + 1.7), 0.25 + 0.5 * hash(id + 9.2));
        float size = 0.028 + 0.05 * hash(id + 4.4);
        float on = step(0.93, r) * smoothstep(size, 0.0, length(mote));
        room += (0.55 + 0.45 * account(r * 7.0)) * on * 0.5
              * smoothstep(0.0, 0.25, depth) * smoothstep(1.0, 0.75, depth);
    }
    vec3 color = mix(uGround, room, uDim);
    // Slow gradients band in eight bits without it.
    color += (hash(gl_FragCoord.xy * 0.713) - 0.5) / 255.0 * uDim;
    oColor = vec4(color, 1.0);
}
