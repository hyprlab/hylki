void main() {
    vec3 dir = normalize(vDir);
    // Kept as roots, or eight bits show as steps.
    oColor = vec4(sqrt(clamp(curtains(dir, uSecs, 44, hash(gl_FragCoord.xy)) * 0.5, 0.0, 1.0)), 1.0);
}
