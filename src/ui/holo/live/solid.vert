// A mesh that stands where it was built.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;

void main() {
    vAt = aPos3;
    vFaces = aNormal;
    vTint = aTint;
    gl_Position = uSee * vec4(aPos3, 1.0);
}
