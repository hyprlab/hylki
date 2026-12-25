// Where a drop runs it wipes the mist from the glass.
in vec2 vIn;
in float vSize;
in float vOwn;
in vec4 vHow;
out vec4 oColor;
uniform float uFades;

void main() {
    float all = 0.8 * smoothstep(1.0, 0.35, length(vIn * vec2(1.0, 0.8)));
    oColor = uFades > 0.0 ? vec4(0.0, 0.0, 0.0, uFades) : vec4(all);
}
