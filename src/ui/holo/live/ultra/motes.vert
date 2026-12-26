// What drifts in the water: specks, the nearest of them out of focus, and
// strings of bubbles.
uniform mat4 uSee;
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uSize;
uniform float uSecs;
out vec2 vAcross;
out vec4 vKind;          // how blurred, how bright, a bubble or not, how far

float mix_(float n, float k) {
    return fract(sin(n * 12.9898 + k * 78.233) * 43758.5453);
}

void main() {
    float n = float(gl_InstanceID);
    vAcross = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
    vec3 own = vec3(mix_(n, 1.0), mix_(n, 2.0), mix_(n, 3.0));
    vec3 at;
    float r;
    vKind.z = 0.0;
    if (gl_InstanceID < 900) {
        // They fill a box the eye is in, and leave it on one side to come
        // back on the other.
        vec3 box = vec3(9.0, 7.5, 5.0);
        vec3 drift = vec3(0.035, -0.012, -0.014) * uSecs + 0.05 * vec3(sin(0.31 * uSecs + 6.3 * own.x), sin(0.27 * uSecs + 6.3 * own.y), cos(0.23 * uSecs + 6.3 * own.z));
        at = uEye + vec3(0.0, 4.2, 0.0) + box * (fract(own + drift / box) - 0.5);
        r = 0.0016 + 0.0034 * pow(mix_(n, 4.0), 5.0);
        vKind.y = 0.35 + 0.65 * mix_(n, 5.0);
    } else {
        float which = floor((n - 900.0) / 40.0), k = mod(n - 900.0, 40.0);
        vec2 root = which < 0.5 ? vec2(-2.35, 4.6) : which < 1.5 ? vec2(3.2, 5.4) : vec2(1.1, 7.6);
        float t = fract(k / 40.0 + uSecs * 0.052 + 0.3 * which), up = t * 9.0;
        float bout = smoothstep(0.1, 0.6, sin(uSecs * (0.13 + 0.03 * which) - t * 2.6 + 1.9 * which));
        r = (0.006 + 0.017 * own.x * own.x) * (1.0 + 0.06 * up) * bout;
        at = vec3(root + vec2(sin(up * 3.1 + 6.3 * own.y), cos(up * 2.7 + 6.3 * own.z)) * (0.025 + 0.02 * up) + (own.yz - 0.5) * 0.10, -9.0 + up);
        r *= smoothstep(-0.05, -0.4, at.z);
        vKind.yz = vec2(1.0);
    }
    float far = max(dot(at - uEye, uAhead), 0.05);
    // As wide as the lens throws what lies nearer than it looks.
    float blur = 0.0021 * abs(1.0 - far / 4.6), pixel = far / uSize.y;
    float wide = max(sqrt(r * r + blur * blur * far * far), 0.9 * pixel);
    vKind.x = clamp(blur * far / wide, 0.0, 1.0);
    vKind.y *= vKind.z > 0.5 ? 1.0 : min(r * r / (wide * wide), 1.0) * smoothstep(0.3, 0.8, far);
    vKind.w = far;
    gl_Position = uSee * vec4(at + (normalize(uRight) * vAcross.x + normalize(uUp) * vAcross.y) * wide, 1.0);
}
