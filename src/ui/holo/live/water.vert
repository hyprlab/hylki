// The water: a sheet that heaves, less so where it is shallow.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // how far off the shore, and how that runs there
uniform mat4 uSee;
out vec3 vAt;
out vec4 vScreen;
out vec2 vShore;

void main() {
    vec2 p = aPos3.xy;
    float deep = max(-bed(p), 0.0);
    vShore = aTint.xy;
    float room = clamp(deep / 1.6, 0.0, 1.0) * exp(-length(p - uEye.xy) / 260.0);
    float z = 0.060 * sin(dot(p, vec2(0.42, 0.31)) - 1.05 * uSecs)
            + 0.042 * sin(dot(p, vec2(0.71, -0.22)) - 1.43 * uSecs + 1.0)
            + 0.026 * sin(dot(p, vec2(-0.35, 1.13)) + 1.71 * uSecs)
            + 0.016 * sin(dot(p, vec2(1.70, 0.92)) - 2.30 * uSecs);
    vAt = vec3(p, z * room + swash(p) * exp(-deep * 0.8));
    // A little toward the eye: where it runs out over the sand the shader
    // says how much of it there is, not which mesh is a hair in front.
    vec3 off = uEye - vAt;
    gl_Position = uSee * vec4(vAt + off * min(0.3 / length(off), 0.5), 1.0);
    vScreen = gl_Position;
}
