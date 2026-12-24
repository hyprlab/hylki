in vec3 aPos3;
in vec3 aNormal;
uniform mat4 uMatrix;
uniform mat4 uTurn;
uniform vec4 uAt;      // where it is in the mesh of colors, and its size
out vec3 vPos;
out vec3 vNormal;

void main() {
    vPos = uAt.xyz + aPos3 * uAt.w;
    vNormal = (uTurn * vec4(aNormal, 0.0)).xyz;
    gl_Position = uMatrix * vec4(aPos3, 1.0);
}
