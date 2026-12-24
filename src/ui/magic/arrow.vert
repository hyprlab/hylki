in vec3 aPos3;
in vec3 aNormal;
uniform mat4 uMatrix;
uniform mat4 uTurn;
out vec3 vPos;
out vec3 vNormal;

void main() {
    vPos = aPos3;
    vNormal = (uTurn * vec4(aNormal, 0.0)).xyz;
    gl_Position = uMatrix * vec4(aPos3, 1.0);
}
