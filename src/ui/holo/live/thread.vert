// A piece of the thread behind a drop, as a strip around it.
in vec2 aPos;
uniform highp sampler2D uDrops;
uniform float uRoom;
uniform float uLine;
uniform float uFirst;    // the row of the table's fours it begins at
out vec2 vAt;
flat out vec3 vFrom;     // where, and how thick
flat out vec3 vTo;

void main() {
    int n = gl_InstanceID + int(uFirst);
    ivec2 at = ivec2(n % 1024, n / 1024 * 2);
    vFrom = texelFetch(uDrops, at, 0).xyz;
    vTo = texelFetch(uDrops, at + ivec2(0, 1), 0).xyz;
    float reach = 1.5 * max(vFrom.z, vTo.z) + 2.5 * uLine;
    vec2 way = vTo.xy - vFrom.xy;
    way = dot(way, way) > 1e-12 ? normalize(way) : vec2(0.0, 1.0);
    vec2 to = aPos * 2.0 - 1.0;
    vAt = (to.y < 0.0 ? vFrom.xy : vTo.xy) + reach * (to.y * way + to.x * vec2(way.y, -way.x));
    gl_Position = vec4(vAt.x * 2.0 / uRoom, vAt.y * 2.0 - 1.0, 0.0, 1.0);
}
