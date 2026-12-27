// The less room a patch of it has left, the brighter it is.
in vec2 vFrom;
in vec2 vTo;
out vec4 oColor;

void main() {
    vec2 a = dFdx(vFrom), b = dFdy(vFrom), c = dFdx(vTo), d = dFdy(vTo);
    float was = abs(a.x * b.y - a.y * b.x), is = max(abs(c.x * d.y - c.y * d.x), 1e-9);
    oColor = vec4(vec3(min(was / is, 14.0)), 1.0);
}
