// A drop on the pane, as a square around it.
in vec2 aPos;
uniform highp sampler2D uDrops;
uniform float uRoom;
uniform float uLine;
uniform float uFades;    // above 0 it is the whole pane that is meant
out vec2 vIn;            // in sizes of the drop
out float vSize;
out float vOwn;
out vec4 vHow;           // how it is drawn out, how it sags, how much shows
out vec2 vUp;            // where its upper end is, 1 long

void main() {
    ivec2 at = ivec2(gl_InstanceID % 1024, gl_InstanceID / 1024 * 2);
    vec4 d = texelFetch(uDrops, at, 0);
    vHow = texelFetch(uDrops, at + ivec2(0, 1), 0);
    vOwn = floor(d.w);
    float leans = (fract(d.w) - 0.5) * 4.0;
    vUp = vec2(sin(leans), cos(leans));
    vSize = d.z;
    vec2 to = aPos * 2.0 - 1.0;
    float reach = 1.55 * (1.0 + length(vHow.xy));
    vIn = to * vec2(reach, reach * (1.0 + 0.5 * vHow.z)) + vec2(0.0, 0.5 * reach * vHow.z);
    vIn = vIn.x * vec2(vUp.y, -vUp.x) + vIn.y * vUp;
    vec2 there = d.xy + vIn * (d.z + 0.6 * uLine);
    gl_Position = vec4(there.x * 2.0 / uRoom, there.y * 2.0 - 1.0, 0.0, 1.0);
    if (uFades > 0.0) gl_Position = vec4(to, 0.0, 1.0);
}
