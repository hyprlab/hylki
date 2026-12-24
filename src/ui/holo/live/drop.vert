// A drop on the pane, as a square around it.
in vec2 aPos;
uniform highp sampler2D uDrops;
uniform float uRoom;
uniform float uLine;
uniform float uFades;    // above 0 it is the whole pane that is meant
out vec2 vIn;
out float vSize;
out float vLong;
out float vOwn;

void main() {
    vec4 d = texelFetch(uDrops, ivec2(gl_InstanceID % 1024, gl_InstanceID / 1024), 0);
    vOwn = floor(d.w);
    vLong = d.w - vOwn;
    vSize = d.z;
    vec2 to = aPos * 2.0 - 1.0;
    // Drawn out upwards, the way it came.
    vIn = to * vec2(1.45, 1.45 + 1.1 * vLong) + vec2(0.0, 1.1 * vLong);
    vec2 at = d.xy + vIn * (d.z + 0.6 * uLine);
    gl_Position = vec4(at.x * 2.0 / uRoom, at.y * 2.0 - 1.0, 0.0, 1.0);
    if (uFades > 0.0) gl_Position = vec4(to, 0.0, 1.0);
}
