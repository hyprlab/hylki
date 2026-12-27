// What falls and what flashes: snow at every distance, dust of ice that hangs
// in the sun, what a bough lets go of, and the crystals on the ground.
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uSize;
uniform float uSecs;
uniform float uBright;
uniform vec4 uSheds[3];  // from where a bough let go, and since when
uniform vec3 uLoads;     // and of how much
uniform highp sampler2D uSparks;
out vec2 vAcross;
out vec4 vLight;         // its light, and how much of what is behind it hides
out vec3 vSort;          // how blurred, its turn, and how far
const int FLAKES = 2860, DUST = 500, SHED = 330;

float mix_(float n, float k) {
    return fract(sin(n * 12.9898 + k * 78.233) * 43758.5453);
}

void main() {
    float n = float(gl_InstanceID), r, much = 1.0, sun;
    vAcross = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
    vec3 own = vec3(mix_(n, 1.0), mix_(n, 2.0), mix_(n, 3.0)), at, glow = vec3(0.0);
    vec3 right = normalize(uRight), up = normalize(uUp), sky = vec3(0.50, 0.62, 0.86);
    bool spark = false, soft = false;
    if (gl_InstanceID < FLAKES) {
        // In boxes one in the other, or none would be left for close by.
        float near = own.x < 0.30 ? 0.30 : own.x < 0.62 ? 0.62 : 1.0;
        vec3 box = vec3(26.0, 24.0, 11.0) * near;
        float slow = 0.34 + 0.30 * mix_(n, 5.0);
        // Summed up over the time: the wind comes and goes.
        vec3 falls = vec3(0.10 * uSecs - 0.29 * cos(0.17 * uSecs), -0.06 * uSecs, -slow * uSecs);
        falls += 0.10 * vec3(sin(uSecs * (0.6 + own.y) + 30.0 * own.z), cos(uSecs * (0.5 + own.z) + 20.0 * own.y), 0.3 * sin(uSecs * 0.9 + 9.0 * own.y));
        vec3 p = fract(vec3(mix_(n, 6.0), mix_(n, 7.0), mix_(n, 8.0)) + falls / box) - 0.5;
        at = vec3(uEye.x, uEye.y + 0.55 * box.y, uEye.z + 0.10 * box.z) + box * p;
        // They come and go at the sides of the box, not at once.
        vec3 rim = smoothstep(vec3(0.5), vec3(0.42), abs(p));
        much = rim.x * rim.y * rim.z;
        r = 0.0010 + 0.0024 * own.y * own.y;
    } else if (gl_InstanceID < FLAKES + DUST) {
        vec3 box = vec3(16.0, 15.0, 6.0);
        vec3 by = vec3(0.05, -0.03, -0.035) * (0.6 + own) * uSecs + 0.05 * sin(0.4 * (1.0 + own.yzx) * uSecs + 6.3 * own);
        vec3 p = fract(vec3(mix_(n, 6.0), mix_(n, 7.0), mix_(n, 8.0)) + by / box) - 0.5;
        at = vec3(uEye.x + 1.0, uEye.y + 9.5, uEye.z + 0.6) + box * p;
        r = 0.0012;
        // A plate as thin as that shows only when it lies just so.
        much = 2.6 * pow(0.5 + 0.5 * sin(uSecs * (1.3 + 2.4 * own.x) + 40.0 * own.y), 26.0);
        sky = vec3(0.0);
        spark = true;
    } else if (gl_InstanceID < FLAKES + DUST + 3 * SHED) {
        int which = (gl_InstanceID - FLAKES - DUST) / SHED;
        vec4 from = uSheds[which];
        float since = from.w - 0.35 * own.x * own.x, load = which == 0 ? uLoads.x : which == 1 ? uLoads.y : uLoads.z;
        // Lumps go ahead, dust stays behind and drifts.
        float heavy = own.y * own.y, pull = mix(0.35, 4.2, heavy);
        float fell = pull * since * since / (1.0 + mix(1.3, 0.25, heavy) * since);
        vec3 spread = (vec3(mix_(n, 6.0), mix_(n, 7.0), mix_(n, 8.0)) - 0.5) * vec3(0.55, 0.40, 0.16) * (0.4 + 0.6 * load);
        at = from.xyz + spread * (1.0 + 0.9 * since * (1.0 - 0.6 * heavy)) + vec3(0.10 * since * since * (1.0 - heavy), 0.0, -fell);
        soft = heavy < 0.55;
        r = soft ? (0.030 + 0.055 * own.z) * (0.5 + 0.55 * since) * (0.5 + 0.5 * load) : 0.0035 + 0.0080 * own.z;
        much = (soft ? 0.085 : 0.85) * smoothstep(0.0, 0.10, since) * smoothstep(soft ? 5.0 : 3.0, 1.0, since) * step(own.z, load * 1.1);
        if (at.z < 0.12) much = 0.0;
    } else {
        // Crystals that lie in the snow, each like a mirror that is not quite
        // still for the eye that looks.
        int k = gl_InstanceID - FLAKES - DUST - 3 * SHED;
        vec4 it = texelFetch(uSparks, ivec2(k % 1024, k / 1024), 0);
        at = it.xyz;
        r = 0.0011 + 0.0012 * own.x;
        much = 5.5 * pow(0.5 + 0.5 * sin(uSecs * (0.25 + 0.55 * own.y) + 40.0 * it.w), 18.0);
        sky = vec3(0.12, 0.16, 0.24);
        spark = true;
    }
    float far = max(dot(at - uEye, uAhead), 0.05), pixel = 2.0 * length(uUp) * far / uSize.y;
    // As wide as the lens throws what lies nearer than it looks.
    float blur = 0.0022 * abs(1.0 - far / 7.0) * smoothstep(9.0, 4.0, far) * far;
    float wide = max(sqrt(r * r + blur * blur), 0.60 * pixel);
    float hides = min(r * r / (wide * wide) * 1.7, 0.94) * much * smoothstep(0.9, 1.7, far) * exp(-far / 46.0);
    sun = much > 0.0 && far > 0.8 ? sunny(at) : 0.0;
    float toward = max(dot(normalize(at - uEye), SUN), 0.0);
    glow = SUNBEAM * uBright * sun * (0.045 + (spark ? 0.60 : 0.26) * pow(toward, 4.0));
    vLight = vec4((sky * 0.95 + glow) * hides, spark ? 0.0 : min(hides, 1.0));
    vSort = vec3(soft ? 1.0 : clamp(blur / wide, 0.0, 1.0), 30.0 * own.z, length(at - uEye));
    gl_Position = hides <= 0.0005 ? vec4(2.0, 2.0, 2.0, 1.0) : uSee * vec4(at + right * wide * vAcross.x + up * wide * vAcross.y, 1.0);
    if (soft) vSort.x = 2.0;
}
