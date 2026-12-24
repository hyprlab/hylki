in vec3 vDir;
out vec4 oColor;

void main() {
    vec3 dir = normalize(vDir);
    vec4 c = clouds(dir);
    vec3 light = sky(dir) * (1.0 - c.a) + disc(dir) * pow(1.0 - c.a, 4.0) + c.rgb;
    oColor = vec4(shown(light), 1.0);
}
