// A butterfly over the meadow, or on a flower that plants.vert bends.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;

void main() {
    vec3 n;
    vAt = winged(aPos3, aTint.w, uHeldIs, uWingsIs, n);
    vFaces = aTint.w > 1.5 ? bodily(aNormal, uHeldIs) : n;
    vTint = aTint;
    vec4 on = uWingsIs[2];
    vAt += uWingsIs[1].y * bent(vec3(0.0, 0.0, uWingsIs[1].z), gust(on.xy), on.z, on.w, uSecs);
    gl_Position = uSee * vec4(vAt, 1.0);
}
