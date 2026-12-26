// What falls and what floats: fine rain, heavy drops from the tips of the
// leaves, and midges and dust where the sun gets in.
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uSize;
uniform float uSecs;
uniform float uRain;
out vec2 vAcross;
out vec4 vKind;          // which of the three, how bright, how blurred, how far
out vec3 vAt;

float mix_(float n, float k) {
    return fract(sin(n * 12.9898 + k * 78.233) * 43758.5453);
}

// Where a midge is from the middle of its own dance: it goes from one spot to
// the next when it likes, hangs there a while, and trembles all along. Nothing
// here is shared between two of them.
vec3 flown(float n, float secs) {
    float beat = secs * (0.30 + 0.70 * mix_(n, 12.0)) + 40.0 * mix_(n, 13.0), turn = floor(beat), since = beat - turn;
    vec3 at = vec3(0.0);
    // Two of these at paces that never meet leave no beat to be seen.
    for (int k = 0; k < 2; k++) {
        float j = turn + 97.0 * float(k), go = smoothstep(0.0, 0.50 + 0.50 * mix_(n + j, 14.0), since);
        vec3 from = vec3(mix_(n + 0.31 * j, 15.0), mix_(n + 0.31 * j, 16.0), mix_(n + 0.31 * j, 17.0));
        vec3 to = vec3(mix_(n + 0.31 * (j + 1.0), 15.0), mix_(n + 0.31 * (j + 1.0), 16.0), mix_(n + 0.31 * (j + 1.0), 17.0));
        at += (mix(from, to, go) - 0.5) * vec3(1.0, 1.0, 0.8) * (k == 0 ? 0.55 : 0.22);
        beat = beat * 2.37 + 5.0;
        turn = floor(beat);
        since = beat - turn;
    }
    vec3 trembles = 5.0 + 9.0 * vec3(mix_(n, 18.0), mix_(n, 19.0), mix_(n, 20.0));
    return at + 0.012 * sin(trembles * secs + 6.3 * trembles.yzx);
}

void main() {
    float n = float(gl_InstanceID);
    vAcross = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
    vec3 own = vec3(mix_(n, 1.0), mix_(n, 2.0), mix_(n, 3.0)), at, long_ = vec3(0.0);
    vec3 right = normalize(uRight), up = normalize(uUp);
    float r;
    vKind = vec4(0.0, 1.0, 0.0, 0.0);
    if (gl_InstanceID < 760) {
        // Rain, in a box before the eye.
        vec3 box = vec3(11.0, 8.5, 6.4), falls = vec3(0.12, 0.0, -6.8 - 1.2 * own.x);
        at = vec3(uEye.x, 5.7, 2.6) + box * (fract(own + falls * uSecs / box) - 0.5);
        long_ = falls * 0.013;
        r = 0.0011;
        vKind.y = step(mix_(n, 5.0), uRain * 1.7) * 0.60;
    } else if (gl_InstanceID < 830) {
        // Drops, each from its own tip, and then from another.
        float beat = uSecs * (0.16 + 0.14 * own.x) + own.y * 7.0, turn = floor(beat), since = fract(beat) / (0.16 + 0.14 * own.x);
        vec3 from = vec3(mix_(n + turn, 6.0) * 2.0 - 1.0, mix_(n + turn, 7.0), mix_(n + turn, 8.0));
        from.y = 2.6 + 6.0 * from.y;
        from.x = from.x * 0.75 * from.y;
        at = vec3(from.xy, 0.9 + 2.6 * from.z - 4.9 * since * since);
        long_ = vec3(0.0, 0.0, -0.005 - 9.8 * since * 0.006);
        r = 0.0017;
        vKind = vec4(1.0, 0.40 * step(0.0, at.z), 0.0, 0.0);
    } else {
        // Midges, and dust.
        vec3 box = vec3(8.0, 8.0, 4.4), pace = 0.6 + 0.9 * vec3(mix_(n, 9.0), mix_(n, 10.0), mix_(n, 11.0)), by;
        bool flies = own.z > 0.80;
        if (flies) {
            by = flown(n, uSecs) + own.x * vec3(0.05, -0.04, 0.0) * uSecs;
        } else {
            // The air carries it all one way, though no two grains alike.
            by = vec3(0.03, -0.02, -0.012) * pace * uSecs + 0.03 * sin(0.4 * pace.yzx * uSecs + 6.3 * own);
        }
        at = vec3(uEye.x, 6.2, 2.0) + box * (fract(own.yzx + by / box) - 0.5);
        r = flies ? 0.0026 : 0.0009 + 0.0016 * own.x * own.x;
        vKind = vec4(2.0, flies ? 1.0 : 0.6, 0.0, 0.0);
    }
    float far = max(dot(at - uEye, uAhead), 0.05), pixel = 2.0 * length(uUp) * far / uSize.y;
    // As wide as the lens throws what lies nearer than it looks.
    float blur = 0.0016 * abs(1.0 - far / 5.0) * far;
    float wide = max(sqrt(r * r + blur * blur), 0.62 * pixel);
    vKind.y *= min(r / wide * (vKind.x > 1.5 ? r / wide : 1.0) * 1.6, 1.0) * smoothstep(0.8, 1.6, far);
    vKind.z = clamp(blur / wide, 0.0, 1.0);
    vKind.w = length(at - uEye);
    vAt = at;
    vec3 line = up * wide, aside = right * wide;
    if (vKind.x < 1.5) {
        line = -0.5 * long_ + up * wide;
    }
    gl_Position = vKind.y <= 0.0 ? vec4(2.0, 2.0, 2.0, 1.0) : uSee * vec4(at + aside * vAcross.x + line * vAcross.y, 1.0);
}
