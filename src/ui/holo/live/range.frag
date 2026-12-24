// The mountains, with miles of air before them.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
out vec4 oColor;

void main() {
    // Gullies too fine for the mesh.
    vec3 rough_ = vec3(texture(uBlock, vAt / 900.0).g, texture(uBlock, vAt / 900.0 + 0.43).g, 0.5) - 0.5;
    rough_ += 0.6 * (vec3(texture(uBlock, vAt / 310.0).g, texture(uBlock, vAt / 310.0 + 0.43).g, 0.5) - 0.5);
    vec3 n = normalize(normalize(vFaces) + 1.5 * vec3(rough_.xy, 0.0));
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec3 rock = mix(vec3(0.035, 0.060, 0.026), vec3(0.16, 0.15, 0.13), smoothstep(0.35, 0.75, vTint.x + 0.35 * (1.0 - n.z)));
    vec3 light = rock * (SUNLIGHT * max(dot(n, uSun), 0.0) + SKYLIGHT * 0.8);
    vec3 haze = sky(normalize(vec3(dir.xy, 0.05))) * vec3(0.74, 0.86, 1.0);
    // The air is thicker over the plain than round the peaks.
    float thick = exp(-max(vAt.z, 0.0) / 1500.0);
    light = mix(haze, light, exp(-far * mix(0.45, 1.0, thick) / 5200.0));
    oColor = vec4(shown(light), 1.0);
}
