in vec2 vWas;
in vec2 vIs;
out vec4 oColor;

void main() {
    vec2 ax = dFdx(vWas), ay = dFdy(vWas), bx = dFdx(vIs), by = dFdy(vIs);
    float was = abs(ax.x * ay.y - ax.y * ay.x), is = abs(bx.x * by.y - bx.y * by.x);
    float light = min(was / max(is, 1e-9), 14.0);
    oColor = vec4(vec3(light), 1.0);
}
