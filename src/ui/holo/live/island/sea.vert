// The water: a sheet that heaves, less so where it is shallow, and rises to
// waves that fall over before the beach.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // how far off the shore, and how that runs there
uniform mat4 uSee;
uniform vec2 uShift;
uniform vec3 uEye;
out vec3 vAt;
out vec2 vShore;

void main() {
    vec2 p = aPos3.xy;
    float deep = max(-bed(p), 0.0), far = length(p - uEye.xy);
    vShore = aTint.xy;
    float z = heaves(p, deep) * exp(-far / 260.0) + swash(p) * exp(-deep * 0.8);
    if (aTint.x < 24.0 && far < 260.0) z += surge(aTint.x, p.y);
    vAt = vec3(p, z);
    // A little toward the eye: where it runs out over the sand the shader
    // says how much of it there is, not which mesh is a hair in front.
    vec3 off = uEye - vAt;
    gl_Position = uSee * vec4(vAt + off * min(0.3 / length(off), 0.5), 1.0);
    gl_Position.xy += uShift * gl_Position.w;
}
