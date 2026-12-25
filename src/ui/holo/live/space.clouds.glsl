// The clouds as they were looked at a moment ago, seen from where the eye is
// now. They are taken to be as far off as most of them are.
uniform mat4 uSee;
uniform highp sampler2D uGas;
uniform highp sampler2D uNext;
uniform float uBetween;
uniform vec2 uSince;     // how far was flown since each was taken
uniform float uTaken;    // how much more than the window they take in

const float MIDDLE = 55.0;

vec2 seen_at(vec3 dir, float since) {
    vec4 at = uSee * vec4(dir * MIDDLE / max(dir.y, 0.2) + vec3(0.0, since, 0.0), 1.0);
    return at.xy / at.w / uTaken * 0.5 + 0.5;
}

vec4 clouds(vec3 dir) {
    return mix(textureLod(uGas, seen_at(dir, uSince.x), 0.0), textureLod(uNext, seen_at(dir, uSince.y), 0.0), uBetween);
}
