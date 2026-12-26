in vec3 aPos3;
in vec3 aNormal;
uniform mat4 uMatrix;
uniform mat4 uTurn;
uniform vec4 uAt;      // where it is in the mesh of colors, and its size
uniform vec4 uPoke;    // where the pointer pulls at it, how far, and its waves
uniform float uPhase;
uniform vec2 uSwell;   // a swell that runs along it: how high, how far by now
out vec3 vPos;
out vec3 vNormal;

void main() {
    // The body is soft: it swells round one place, with waves going out from
    // there. sway.rs has the same sum for its tests.
    vec2 off = aPos3.xy - uPoke.xy;
    float r = sqrt(dot(off, off) + 0.04);
    float hill = uPoke.z * exp(-r * r * 3.2);
    float fade = uPoke.w * exp(-1.1 * r);
    float turn = 6.0 * r - uPhase;
    // waves.rs has this one for its tests.
    float run = 4.0 * aPos3.x - uSwell.y;
    vec3 at = aPos3 + vec3(0.0, 0.0, hill + fade * sin(turn) + uSwell.x * sin(run));
    vec2 slope = (-6.4 * r * hill + fade * (6.0 * cos(turn) - 1.1 * sin(turn))) * off / r;
    slope.x += 4.0 * uSwell.x * cos(run);
    vec3 normal = vec3(aNormal.xy - slope * aNormal.z, aNormal.z);
    vPos = uAt.xyz + aPos3 * uAt.w;
    vNormal = (uTurn * vec4(normal, 0.0)).xyz;
    gl_Position = uMatrix * vec4(at, 1.0);
}
