// All that grows. It moves a little in the air, and a leaf nods when a
// large drop hits it.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is, how far across, which leaf, how far along
uniform mat4 uSee;
// Drawn twice, first for its depth alone, it has to lie where it lay.
invariant gl_Position;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform float uFlat;     // 1 to be seen from above
uniform vec4 uShaded;
uniform float uSecs;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vOwn;           // its plant's number, and how far out and up it is on that
uniform float uRain;

void main() {
    ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
    vec3 p = aPos3 * how.x;
    p.xy = round_ * p.xy;
    int kind = int(aTint.x + 0.5);
    if (kind >= STALK) {
        float reach = dot(p, p);
        if (how.w > 0.5) reach *= 0.25;
        float time = uSecs * 0.8 + how.y;
        p.xy += min(reach, 6.0) * 0.0065 * vec2(sin(time + 0.7 * place.x), cos(0.8 * time + 0.5 * place.y));
        float along = aTint.w * aTint.w, own = aTint.z * 17.0 + how.y;
        float beat = uSecs * (0.12 + 0.10 * fract(own * 3.1)) + own, since = fract(beat) * 5.0;
        // What is only a hand long gives way by less.
        float light_ = kind == EAR || kind == BANANA || kind == SLIT ? 1.0 : 0.22;
        p.z -= along * how.x * light_ * (0.10 * (0.25 + 0.75 * uRain) * exp(-since * 1.6) * sin(since * 9.0) + 0.012 * sin(2.3 * uSecs + own * 5.0));
    }
    vAt = place.xyz + p;
    vFaces = vec3(round_ * aNormal.xy, aNormal.z);
    vTint = aTint;
    // A vine or a trunk has no heart that would be dark.
    vOwn = how.w > 0.5 ? vec3(how.y, 1.0, 1.0) : vec3(how.y, length(aPos3.xy), aPos3.z);
    if (uFlat > 0.5) {
        gl_Position = vec4((vAt.xy - uShaded.xy) / uShaded.zw * 2.0 - 1.0, -vAt.z / 20.0, 1.0);
    } else {
        gl_Position = uSee * vec4(vAt, 1.0);
    }
}
