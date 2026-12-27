// The bed and what grows on it. Corals stand where the table says.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform vec2 uShift;
uniform float uSecs;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places, or -1 for the bed itself
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;          // for corals: how open, made like what, how far out, how young
out vec3 vOwn;           // where on the coral, in meters
out float vHue;

void main() {
    vAt = aPos3;
    vFaces = aNormal;
    vTint = aTint;
    vOwn = aPos3;
    vHue = -1.0;
    if (uFirst >= 0) {
        ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
        vec4 place = texelFetch(uPlaces, at, 0), how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
        mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
        vec3 p = aPos3 * how.x;
        // No two of them are drawn alike.
        vOwn = p + 7.0 * place.w;
        // Soft ones give way to the water.
        float t = how.w * max(aPos3.z, 0.0);
        p.xy = round_ * p.xy + t * t * how.x * 0.5 * vec2(sin(0.9 * uSecs + 0.3 * place.x), 0.6 * cos(0.7 * uSecs + 0.4 * place.y));
        vAt = place.xyz + p;
        vFaces = vec3(round_ * aNormal.xy, aNormal.z);
        vHue = how.y;
    }
    gl_Position = uSee * vec4(vAt, 1.0);
    gl_Position.xy += uShift * gl_Position.w;
}
