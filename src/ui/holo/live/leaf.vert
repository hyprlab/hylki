// Palms and shrubs, moved by the wind.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is, how loose, which frond, how far along it
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform float uFlat;     // 1 to be laid on the ground as a shadow
uniform vec4 uShaded;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;

void main() {
    ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    mat2 round_ = mat2(cos(place.w), sin(place.w), -sin(place.w), cos(place.w));
    vec3 p = aPos3 * how.x;
    p.xy = round_ * p.xy;
    vec3 n = vec3(round_ * aNormal.xy, aNormal.z);

    // A slow breath of wind, and the quicker play of each leaf in it.
    float breath = 0.5 + 0.5 * sin(0.45 * uSecs + 0.05 * place.x - 0.03 * place.y);
    breath = 0.35 + 0.65 * breath * (0.7 + 0.3 * sin(1.3 * uSecs + how.y));
    float tall = p.z / 10.0;
    p.xy += vec2(0.80, 0.25) * tall * tall * how.z * (0.35 * breath + 0.10 * sin(1.15 * uSecs + how.y));
    float along = aTint.w * aTint.w;
    float phase = aTint.z * TAU + how.y;
    p.z += along * how.z * (0.16 * sin(1.7 * uSecs + phase) + 0.10 * sin(2.9 * uSecs + 1.7 * phase)) * breath;
    p.xy += along * how.z * vec2(0.30, 0.12) * breath * (0.6 + 0.4 * sin(2.1 * uSecs + phase));
    p += aTint.y * 0.045 * vec3(0.4, 0.3, 1.0) * sin(4.3 * uSecs + phase + 9.0 * aTint.w) * breath;

    vAt = place.xyz + p;
    vFaces = n;
    vTint = vec4(aTint.xyz, how.y);
    if (uFlat > 0.5) {
        vec2 down = vAt.xy - uSun.xy / uSun.z * max(vAt.z - place.z, 0.0);
        gl_Position = vec4((down - uShaded.xy) / uShaded.zw * 2.0 - 1.0, 0.0, 1.0);
    } else {
        gl_Position = uSee * vec4(vAt, 1.0);
    }
}
