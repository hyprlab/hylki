// What the rooms painted on plates share. The plates are renderings of one
// scene (tools/holo-scenes), 16 to 9, their first row on top: the sky, what
// stands before it, and maps of what is where. What moves is added here.
// All that moves by the room's own time comes back to its beginning at 1.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform vec4 uRoom;
uniform vec2 uVanish;
uniform vec3 uGround;
uniform float uDim;      // 0 the window's own ground, 1 the room
uniform float uTime;     // one round, 0 to 1
uniform float uTravel;
uniform float uRush;     // how fast the stack is moving
uniform sampler2D uSky;
uniform sampler2D uLand;
uniform sampler2D uMaps;  // red: whether there is land; the rest is each room's
uniform sampler2D uWater; // a tile: how water leans (red, green), light (blue)

const float TAU = 6.2831853;
const float WIDE = 16.0 / 9.0;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// From 1 at `from` down to 0 at `to`, which is the greater.
float fall(float from, float to, float x) {
    return 1.0 - smoothstep(from, to, x);
}

// Soft noise that repeats after `round` cells.
float soft(vec2 p, vec2 round_) {
    vec2 i = floor(p), f = p - i;
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    vec2 a = mod(i, round_), b = mod(i + 1.0, round_);
    return mix(mix(hash(a), hash(vec2(b.x, a.y)), f.x),
               mix(hash(vec2(a.x, b.y)), hash(b), f.x), f.y);
}

float around(float u, float cells, float turns) {
    return soft(vec2(u * cells + cells * turns * uTime, 0.5), vec2(cells, 1.0));
}

// Where on the plates a point of the window is: they cover it all, cut off
// evenly but for `hold`, the part that stays when there is least room. A
// little is kept back for the eye to move in.
vec2 plate(vec2 win, vec2 hold) {
    float room = uRoom.x / uRoom.y;
    vec2 part = room > WIDE ? vec2(1.0, WIDE / room) : vec2(room / WIDE, 1.0);
    part *= 0.965 - 0.012 * uRush;
    return hold * (1.0 - part) + win / uRoom.xy * part;
}

// How far the eye has moved to the side: a little with the time, and with
// every message walked past.
float sway() {
    return 0.6 * sin(TAU * uTime * 9.0) + 0.9 * sin(uTravel * 0.7);
}

// The way a point of the plates is seen in, by the camera they were rendered
// with: how much its half width takes in, and how it is raised.
vec3 way(vec2 at, float across, vec2 pitch) {
    float x = (at.x * 2.0 - 1.0) * across;
    float y = (1.0 - at.y * 2.0) * across / WIDE;
    return normalize(vec3(x, pitch.x - y * pitch.y, pitch.y + y * pitch.x));
}

vec2 seen(vec3 dir, float across, vec2 pitch) {
    float ahead = max(dir.y * pitch.x + dir.z * pitch.y, 0.05);
    vec2 on = vec2(dir.x, dir.z * pitch.x - dir.y * pitch.y) / (ahead * across);
    return vec2(0.5 + 0.5 * on.x, 0.5 - 0.5 * on.y * WIDE);
}

// The clouds, carried along by `flow` and changing as they go: two copies
// set out half a turn apart, and each fades while it starts over.
vec3 clouds(vec2 at, vec2 flow, float turns) {
    float p = fract(uTime * turns), q = fract(p + 0.5);
    vec3 one = texture(uSky, at - flow * (p - 0.5)).rgb;
    vec3 two = texture(uSky, at - flow * (q - 0.5)).rgb;
    return mix(one, two, smoothstep(0.0, 1.0, abs(2.0 * p - 1.0)));
}

// Beams of light, `off` from where they come from: two fans turning against
// each other.
float beams(vec2 off, float slow) {
    float u = atan(off.y, off.x) / TAU + 0.5;
    float broad = smoothstep(0.30, 0.88, 0.5 * (around(u, 58.0, slow) + around(u, 41.0, -slow)));
    float fine = smoothstep(0.42, 0.90, 0.5 * (around(u, 150.0, -slow) + around(u, 113.0, slow)));
    return broad * (0.62 + 0.38 * fine) + 0.16 * fine;
}

void put(vec3 room) {
    vec3 color = mix(uGround, clamp(room, 0.0, 1.0), uDim);
    // Slow gradients band in eight bits without it.
    color += (hash(gl_FragCoord.xy * 0.713) - 0.5) / 255.0 * uDim;
    oColor = vec4(color, 1.0);
}
