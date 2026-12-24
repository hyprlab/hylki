// A sheet in the room: a grid bent in depth, turned, and seen in
// perspective. Units are window pixels, y down, z toward the eye.
in vec2 aPos;

uniform vec4 uRoom;    // window width, height, eye distance, unused
uniform vec2 uVanish;
uniform vec4 uRect;    // the sheet, upright at uZ
uniform float uZ;
uniform vec3 uRot;     // tilt (x), turn (y), roll (z)
uniform vec3 uBend;    // down the page, across it, curl of the foot
uniform float uPad;    // drawn past the edge, for its soft outline

out vec2 vAt;
out vec3 vNormal;

const float PI = 3.14159265;

float lift(vec2 t) {
    float foot = max(t.y - 0.62, 0.0) / 0.38;
    return uBend.x * sin(PI * clamp(t.y, 0.0, 1.0))
         + uBend.y * sin(PI * clamp(t.x, 0.0, 1.0))
         + uBend.z * foot * foot * (0.55 + 0.45 * cos(t.x * 2.0 * PI));
}

vec3 turned(vec3 p) {
    vec3 s = sin(uRot), c = cos(uRot);
    p = vec3(p.x, p.y * c.x - p.z * s.x, p.y * s.x + p.z * c.x);
    p = vec3(p.x * c.y + p.z * s.y, p.y, -p.x * s.y + p.z * c.y);
    return vec3(p.x * c.z - p.y * s.z, p.x * s.z + p.y * c.z, p.z);
}

void main() {
    vec2 at = aPos * (uRect.zw + 2.0 * uPad) - uPad;
    vec2 t = at / uRect.zw;
    vec2 e = vec2(0.01, 0.0);
    float h = lift(t);
    float dx = (lift(t + e.xy) - lift(t - e.xy)) / (0.02 * uRect.z);
    float dy = (lift(t + e.yx) - lift(t - e.yx)) / (0.02 * uRect.w);
    vNormal = turned(normalize(vec3(-dx, -dy, 1.0)));
    vAt = at;

    vec3 p = turned(vec3(at - 0.5 * uRect.zw, h));
    p += vec3(uRect.xy + 0.5 * uRect.zw, uZ);
    float w = (uRoom.z - p.z) / uRoom.z;
    vec2 win = uVanish * w + (p.xy - uVanish);
    gl_Position = vec4(2.0 * win.x / uRoom.x - w, w - 2.0 * win.y / uRoom.y,
                       -p.z / 20000.0 * w, w);
}
