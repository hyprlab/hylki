// Trees and bushes, each where the table says, in the wind.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is, how open it lies, a number of its own, how high up
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vOwn;           // where it stands, and its hue

void main() {
    ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
    vec3 p = aPos3 * how.x;
    p.xy = round_ * p.xy;
    // The whole crown gives a little, and every twig trembles by itself.
    float blown = gust(place.xy);
    p.xy += vec2(0.93, 0.36) * aTint.w * aTint.w * (0.10 + 0.34 * blown + 0.05 * sin(0.9 * uSecs + how.y));
    if (aTint.x > 0.5) {
        float phase = 40.0 * aTint.z + how.y;
        p += (0.025 + 0.055 * blown) * vec3(sin(2.3 * uSecs + phase), cos(1.9 * uSecs + 1.7 * phase), sin(3.1 * uSecs + 2.3 * phase));
    }
    vAt = place.xyz + p;
    vFaces = vec3(round_ * aNormal.xy, aNormal.z);
    vTint = aTint;
    vOwn = vec3(place.xy, how.z);
    gl_Position = uSee * vec4(vAt, 1.0);
}
