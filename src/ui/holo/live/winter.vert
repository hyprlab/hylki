// All that stands in the woods, seen by the eye or by the sun.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and how open it lies, across, which, how far along
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform float uFlat;     // 1 as the sun sees it
uniform float uSecs;
// Drawn twice, first for its depth alone, it has to lie where it lay.
invariant gl_Position;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vHere;          // where on its plant, which does not move with the wind
out vec2 vOwn;           // its number, and how white the frost has made it

void main() {
    ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
    vec3 p = aPos3 * how.x;
    p.xy = round_ * p.xy;
    // The wind is slow, and what is heavy with snow hardly heeds it.
    float time = uSecs * 0.55 + how.y, out_ = length(p.xy), high = max(p.z, 0.0);
    float gust = 0.5 + 0.5 * sin(uSecs * 0.13 + 0.12 * place.x);
    p.xy += how.w * high * min(high, 7.0) * 0.0009 * (0.4 + gust) * vec2(sin(time), 0.7 * cos(0.83 * time));
    p.z += how.w * out_ * min(high * 2.0, 1.0) * 0.007 * (0.3 + gust) * sin(time * 1.9 + 2.4 * atan(p.y, p.x) + high * 1.3);
    vAt = place.xyz + p;
    vFaces = vec3(round_ * aNormal.xy, aNormal.z);
    vTint = aTint;
    vHere = aPos3 * how.x + how.y * vec3(0.37, 0.61, 0.0);
    vOwn = how.yz;
    if (uFlat > 0.5) {
        vec3 s = from_sun(vAt);
        gl_Position = vec4(s.xy * 2.0 - 1.0, 1.0 - 2.0 * s.z, 1.0);
    } else {
        gl_Position = uSee * vec4(vAt, 1.0);
    }
}
