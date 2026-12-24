in vec3 aPos3;
in vec3 aNormal;
uniform mat4 uMatrix;
uniform mat4 uTurn;
uniform vec4 uAt;      // where it is in the mesh of colors, and its size
uniform vec4 uPoke;    // where the pointer pulls at it, how far, and its waves
uniform float uPhase;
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
    vec3 at = aPos3 + vec3(0.0, 0.0, hill + fade * sin(turn));
    vec2 slope = (-6.4 * r * hill + fade * (6.0 * cos(turn) - 1.1 * sin(turn))) * off / r;
    vec3 normal = vec3(aNormal.xy - slope * aNormal.z, aNormal.z);
    vPos = uAt.xyz + aPos3 * uAt.w;
    vNormal = (uTurn * vec4(normal, 0.0)).xyz;
    gl_Position = uMatrix * vec4(at, 1.0);
}
