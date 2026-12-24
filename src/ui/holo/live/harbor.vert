// The city, and boats that go where they are told.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform vec4 uMove;      // where it is, 1 or -1 for the way it heads, how it leans
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;

void main() {
    vec3 p = aPos3, n = aNormal;
    p.xy *= uMove.z;
    n.xy *= uMove.z;
    p.y += uMove.w * p.z;
    vAt = p + vec3(uMove.xy, 0.0);
    vFaces = n;
    vTint = aTint;
    gl_Position = uSee * vec4(vAt, 1.0);
}
