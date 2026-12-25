// The plain room behind the sheets: the window's ground giving way to the
// dark.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform vec4 uRoom;
uniform vec2 uVanish;
uniform vec3 uGround;
uniform vec3 uDark;
uniform float uDim;      // 0 the window's own ground, 1 the room

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

void main() {
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    float far = length(win - uVanish) / length(uRoom.xy);
    vec3 color = mix(uGround, uDark * (1.0 - 0.45 * far), uDim);
    // Slow gradients band in eight bits without it.
    color += (hash(gl_FragCoord.xy * 0.713) - 0.5) / 255.0 * uDim;
    oColor = vec4(color, 1.0);
}
