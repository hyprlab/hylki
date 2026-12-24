uniform float uDown;     // -1 as the water has it

void main() {
    vec3 dir = normalize(vDir);
    dir.z *= uDown;
    vec3 c = night(dir);
    vec2 q = vec2(atan(dir.x, dir.y), asin(clamp(dir.z, -1.0, 1.0))) * 70.0;
    vec2 cell = floor(q), h = hash2(cell);
    float r = length(fract(q) - 0.2 - 0.6 * h) / 70.0 * uSize.y;
    c += vec3(0.75, 0.82, 1.0) * 0.55 * pow(hash(cell + 3.0), 14.0) * exp(-r * r * 1.4) * smoothstep(0.16, 0.42, dir.z);
    oColor = vec4(shown(c) + (hash(gl_FragCoord.xy) - 0.5) / 255.0, 1.0);
}
