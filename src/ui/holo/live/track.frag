// Where a drop runs it wipes the glass.
in vec2 vIn;
in float vSize;
in float vLong;
in float vOwn;
out vec4 oColor;
uniform float uFades;

void main() {
    float some = uFades > 0.0 ? uFades : 0.75 * smoothstep(1.05, 0.55, length(vIn * vec2(1.0, 0.8)));
    oColor = vec4(some);
}
