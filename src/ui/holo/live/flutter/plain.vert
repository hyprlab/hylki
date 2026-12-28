// A butterfly over the meadow, on a flower that bloom.vert sways.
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
    float swing = 0.04 + 0.13 * gust(on.xy) + 0.022 * sin(uSecs * (2.2 + on.z) + 6.0 * on.w);
    vAt.xy += uWingsIs[1].y * vec2(0.93, 0.36) * swing * (0.4 + uWingsIs[1].z);
    gl_Position = uSee * vec4(vAt, 1.0);
}
