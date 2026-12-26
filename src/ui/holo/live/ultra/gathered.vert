// The net of light: a sheet of rays from the sun, each bent where it meets
// the surface, laid out where they come down. Where they crowd it is bright.
in vec2 aPos;
uniform float uDeep;
out vec2 vWas;
out vec2 vIs;

void main() {
    vec2 at = (aPos * 1.24 - 0.12) * TILE;
    vec3 n = normalize(vec3(-leaning(at, 26.0), 1.0));
    // As much as they are off the way they would take through a flat one.
    vec3 down = refract(-normalize(vec3(SUN.xy * 1.3333, sqrt(1.0 - dot(SUN.xy, SUN.xy) * 1.7777))), n, 0.75);
    vec2 to = at - (down.xy / down.z - SUN.xy / SUN.z) * uDeep;
    vWas = at;
    vIs = to;
    gl_Position = vec4(to / TILE * 2.0 - 1.0, 0.0, 1.0);
}
