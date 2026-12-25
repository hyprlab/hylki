// Blades of grass. None of them is kept anywhere: which one it is says where
// it stands and how it has grown, and it stays there as the eye goes by.
uniform mat4 uSee;
uniform vec4 uSquares[60];
uniform int uEach;       // blades in a square
uniform int uPoints;     // of one blade
uniform float uSide;     // of a square
uniform float uBand;
uniform vec4 uBlade;     // how high and wide, from where, how far
uniform float uPixel;
out vec3 vColor;

uvec4 stirred(uvec4 v) {
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v ^= v >> 16u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return v;
}

void main() {
    int s = gl_InstanceID / uEach;
    vec4 two = uSquares[s / 2];
    vec2 square = (s % 2 == 0) ? two.xy : two.zw;
    uvec4 r = stirred(uvec4(uint(int(square.x) + 4096), uint(int(square.y) + 4096), uint(gl_InstanceID % uEach), uint(uBand) + 7u));
    vec4 a = vec4(r & 0xFFFFu) / 65535.0;
    vec4 b = vec4(r >> 16u) / 65535.0;

    vec2 foot = (square + a.xy) * uSide;
    vec3 root = vec3(foot, ground(foot));
    vec3 off = root - uEye;
    float far = length(off.xy);
    // They come up and go down one by one where the bands meet.
    float here = smoothstep(uBlade.w, uBlade.w * (0.72 + 0.20 * a.z), far)
               * (uBlade.z > 0.0 ? smoothstep(uBlade.z * (0.88 + 0.12 * b.x), uBlade.z * 1.22, far) : 1.0);
    // Past the tables nobody knows how high the ground lies.
    vec2 on = abs((foot - uField.xy) / uField.z - 0.5);
    here *= 1.0 - smoothstep(0.46, 0.495, max(on.x, on.y));
    if (here <= 0.0) {
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
        vColor = vec3(0.0);
        return;
    }
    // Tufts stand higher than what grows between them.
    float tuft = textureLod(uBlock, vec3(foot / 5.5, 0.4), 0.0).g;
    float tall = rank(foot);
    vec2 worn = track(foot);
    float high = uBlade.x * (0.42 + 0.60 * a.w + 1.35 * max(tuft - 0.42, 0.0)) * (0.78 + 0.75 * tall) * here;
    // Trodden down by the track, and gone where the wheels run.
    high *= (1.0 - 0.52 * worn.y) * (1.0 - smoothstep(0.25, 0.75, worn.x + 0.3 * (a.z - 0.5)));
    float wide = max(uBlade.y * (0.75 + 0.5 * b.y), 1.15 * uPixel * far);

    int last = uPoints - 1;
    float t = float(gl_VertexID / 2) / float(last / 2);
    float side = gl_VertexID == last ? 0.0 : (gl_VertexID % 2 == 0 ? -1.0 : 1.0);

    float blown = gust(foot);
    float turn = TAU * b.z;
    vec2 lean = vec2(cos(turn), sin(turn)) * (0.18 + 0.42 * b.w);
    float quiver = sin(uSecs * (3.1 + 2.0 * b.x) + TAU * a.z + 0.6 * foot.x);
    lean += vec2(0.93, 0.36) * (0.10 + 0.95 * blown + (0.05 + 0.13 * blown) * quiver);
    float bend = t * t;
    float reach = length(lean);
    vec3 at = root;
    at.xy += lean * high * bend * 0.85;
    at.z += high * (t - 0.30 * min(reach, 1.3) * bend) - 0.02;
    vec2 across = normalize(vec2(off.y, -off.x));
    float slim = 1.0 - 0.72 * pow(t, 1.8);
    at.xy += across * side * wide * 0.5 * slim;

    // The hill's own slope, so that the light draws the hills and not only
    // the blades.
    float e = 0.7;
    vec3 n = normalize(vec3(ground(foot - vec2(e, 0.0)) - ground(foot + vec2(e, 0.0)),
                            ground(foot - vec2(0.0, e)) - ground(foot + vec2(0.0, e)), 2.0 * e));
    vec3 face = normalize(vec3(cos(turn), sin(turn), 0.35) + vec3(lean * bend, 0.0));
    vec3 dir = normalize(off);
    float open = sunny(foot) * cloudless(foot);
    float toward = max(dot(dir, uSun), 0.0);
    vec3 base = green(foot) * (0.62 + 0.76 * b.y);
    // Some of another kind, blue-green or yellow, and some gone dry.
    base = mix(base, vec3(0.045, 0.130, 0.050), 0.65 * step(0.80, a.z));
    base = mix(base, vec3(0.190, 0.235, 0.035), 0.55 * step(a.z, 0.16));
    base = mix(base, vec3(0.340, 0.290, 0.100), 0.52 * step(0.95 - 0.12 * tall, b.x) * (0.4 + 0.6 * t));
    if (far > 26.0) base = flowered(base, foot, smoothstep(26.0, 80.0, far) * smoothstep(0.2, 1.0, t));
    // Deep in the grass there is little light; the tips have it all.
    float deep = mix(0.14, 1.0, pow(t, 0.9)) * mix(0.62, 1.22, tuft);
    deep = mix(deep, 0.80 + 0.20 * t, smoothstep(12.0, 60.0, far));
    deep = mix(deep, 0.75 + 0.35 * t, 0.8 * worn.y);
    float slope = clamp(dot(n, uSun) * 0.92 + 0.12, 0.0, 1.0);
    vec3 light = SUNLIGHT * open * (slope * (0.72 + 0.50 * abs(dot(face, uSun)))
               + (0.16 + 0.62 * pow(toward, 3.0)) * t * vec3(0.92, 1.05, 0.30));
    light += SKYLIGHT * (0.55 + 0.45 * n.z);
    vec3 color = base * light * deep;
    // The gloss that shows where a gust lays them over.
    color += SUNLIGHT * open * 0.040 * blown * t * pow(max(dot(reflect(dir, face), uSun), 0.0), 3.0);
    vColor = shown(airy(color, off));
    // What has shrunk to nothing is not drawn at all.
    gl_Position = high < 0.012 ? vec4(0.0, 0.0, 2.0, 1.0) : uSee * vec4(at, 1.0);
}
