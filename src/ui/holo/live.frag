// A live scene behind the sheets: the picture just taken of it, drawn a
// little nearer while one place turns into another, its lights spread as an
// eye spreads them, and out of the window's own ground as the mode comes up.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform sampler2D uScene;
uniform vec4 uCut;       // the part of it that shows: corner and size
uniform vec4 uRoom;
uniform vec2 uVanish;
uniform vec3 uGround;
uniform float uDim;      // 0 the window's own ground, 1 the room
uniform float uRush;     // how fast that goes

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

void main() {
    vec2 far = vec2(uVanish.x, uRoom.y - uVanish.y) / uRoom.xy;
    vec2 at = far + (vUv - far) * (1.0 - 0.030 * uRush);
    at = uCut.xy + at * uCut.zw;
    vec3 room = texture(uScene, at).rgb;
    vec3 spread = 0.40 * textureLod(uScene, at, 3.0).rgb + 0.35 * textureLod(uScene, at, 4.5).rgb
                + 0.25 * textureLod(uScene, at, 6.0).rgb;
    vec3 light = max(spread - 0.72, 0.0) * 0.55;
    room = 1.0 - (1.0 - room) * (1.0 - light);
    vec2 edge = vUv - 0.5;
    room *= 1.0 - 0.18 * dot(edge, edge);
    vec3 color = mix(uGround, room, uDim);
    // Slow gradients band in eight bits without it.
    color += (hash(gl_FragCoord.xy * 0.713) - 0.5) / 255.0 * uDim;
    oColor = vec4(color, 1.0);
}
