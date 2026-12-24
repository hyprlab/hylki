// The bed and what grows on it. Soft ones give way to the swell.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places, or -1 for the bed itself
uniform float uSecs;
uniform float uFlat;     // 1 to be seen from above
uniform vec4 uShaded;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out float vHue;

void main() {
    vAt = aPos3;
    vFaces = aNormal;
    vTint = aTint;
    vHue = -1.0;
    if (uFirst >= 0) {
        ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
        vec4 place = texelFetch(uPlaces, at, 0);
        vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
        mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
        vec3 p = aPos3 * how.x;
        float t = how.w * max(aPos3.z, 0.0);
        float own = 6.2831853 * aPos3.x + 4.0 * aPos3.y;
        p.xy = round_ * p.xy + how.x * (t * t * 0.42 + 0.035 * t) * vec2(sin(0.95 * uSecs + 0.5 * place.x + 0.35 * own), 0.7 * cos(0.75 * uSecs + 0.6 * place.y + 0.3 * own));
        vAt = place.xyz + p;
        vFaces = vec3(round_ * aNormal.xy, aNormal.z);
        vHue = how.y;
    }
    if (uFlat > 0.5) {
        gl_Position = vec4((vAt.xy - uShaded.xy) / uShaded.zw * 2.0 - 1.0, -(vAt.z + 10.0) / 20.0, 1.0);
    } else {
        gl_Position = uSee * vec4(vAt, 1.0);
    }
}
