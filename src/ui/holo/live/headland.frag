// The hills across the water, under trees.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
out vec4 oColor;

void main() {
    if (vAt.z < -1.0) discard;
    vec3 off = vAt - uEye;
    vec3 rough_ = vec3(texture(uBlock, vAt / 260.0).g, texture(uBlock, vAt / 260.0 + 0.43).g, 0.5) - 0.5;
    rough_ += 0.7 * (vec3(texture(uBlock, vAt / 83.0).g, texture(uBlock, vAt / 83.0 + 0.43).g, 0.5) - 0.5);
    vec3 n = normalize(normalize(vFaces) + 1.3 * vec3(rough_.xy, 0.0));
    float fine = texture(uBlock, vAt / 71.0).g;
    vec3 trees = mix(vec3(0.016, 0.040, 0.016), vec3(0.070, 0.095, 0.034), fine);
    trees = mix(trees, vec3(0.20, 0.13, 0.095), smoothstep(0.62, 0.42, normalize(vFaces).z) * 0.8);
    vec3 light = trees * (SUNLIGHT * max(dot(n, uSun), 0.0) + SKYLIGHT * (0.5 + 0.5 * n.z));
    oColor = vec4(shown(airy(light, off, 3400.0)), 1.0);
}
