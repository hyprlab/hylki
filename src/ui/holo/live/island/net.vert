// Light on its way to the bed: a fine sheet of it, bent by the waves it came
// through.
in vec2 aPos;
uniform highp sampler2D uWaves1;
uniform highp sampler2D uWaves2;
uniform float uDeep;     // how far down, in tiles
out vec2 vFrom;
out vec2 vTo;

void main() {
    vec2 at = aPos * 1.30 - 0.15;
    vec2 lean = textureLod(uWaves1, at, 1.0).yz + textureLod(uWaves2, at * 5.0, 2.0).yz;
    vFrom = at;
    vTo = at - lean * uDeep;
    gl_Position = vec4(vTo * 2.0 - 1.0, 0.0, 1.0);
}
