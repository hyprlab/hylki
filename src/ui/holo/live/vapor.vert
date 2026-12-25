// Everything that stands or floats in the scene.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;
uniform float uFlat;     // 1 to be seen by the key light
uniform float uSecs;
out vec3 vAt;
out vec3 vFaces;
out vec4 vTint;
out vec3 vOwn;           // where it is on the thing itself
out float vWhich;
out vec2 vTurn;          // how it is turned



void main() {
    ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
    vec4 place = texelFetch(uPlaces, at, 0);
    vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
    // Some go round and round; some only sway, and never show their thin side.
    float turn_ = place.w + (how.z < 0.0 ? -how.z * sin(how.w * uSecs) : how.w * uSecs);
    mat2 round_ = mat2(cos(turn_), sin(turn_), -sin(turn_), cos(turn_));
    vec3 p = aPos3 * how.x;
    p.xy = round_ * p.xy;
    // What turns floats, and rises and sinks as it does.
    if (how.w != 0.0) p.z += 0.07 * sin(uSecs * 0.55 + how.y);
    int kind = int(aTint.x + 0.002);
    if (how.z > 0.0) {
        // The palms sway as on any other beach.
        float breath = 0.35 + 0.65 * (0.5 + 0.5 * sin(0.45 * uSecs + how.y));
        float tall = p.z / 10.0, along = kind == PALM || kind == STALK ? aTint.w * aTint.w : 0.0, phase = aTint.z * TAU + how.y;
        p.xy += vec2(0.5, 0.2) * tall * tall * (0.35 * breath + 0.10 * sin(1.1 * uSecs + how.y));
        p.z += along * (0.11 * sin(1.5 * uSecs + phase) + 0.06 * sin(2.6 * uSecs + 1.7 * phase)) * breath;
        p.xy += along * vec2(0.20, 0.08) * breath * (0.6 + 0.4 * sin(1.9 * uSecs + phase));
    }
    vAt = place.xyz + p;
    vFaces = vec3(round_ * aNormal.xy, aNormal.z);
    vTint = aTint;
    vOwn = aPos3;
    vWhich = how.y;
    vTurn = round_[0];
    gl_Position = uFlat > 0.5 ? vec4(from_key(vAt) * 2.0 - 1.0, 1.0) : uSee * vec4(vAt, 1.0);
}
