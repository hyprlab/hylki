in vec3 vDir;
uniform highp sampler2D uCloudsWas;
uniform highp sampler2D uCloudsNow;
uniform float uCloudsMix;
out vec4 oColor;

void main() {
    vec3 dir = normalize(vDir);
    // As island/heaven.glsl has it laid out: finest over the horizon.
    float up = asin(clamp(dir.z, 0.004, 1.0)), v = sqrt(up / SPAN.y);
    vec2 at = vec2(0.5 + 0.5 * atan(dir.x, dir.y) / SPAN.x, 1.0 - abs(1.0 - v));
    vec4 c = mix(texture(uCloudsWas, at), texture(uCloudsNow, at), uCloudsMix);
    vec3 light = dome(dir) * (1.0 - c.a) + c.rgb * c.rgb * 5.0;
    light += vec3(60.0, 54.0, 44.0) * smoothstep(0.999880, 0.999940, dot(dir, SUN)) * pow(1.0 - 0.8 * c.a, 2.0);
    oColor = vec4(shown(light), 1.0);
}
