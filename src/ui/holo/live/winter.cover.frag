// Only how much of a point a thing covers.
in vec4 vTint;
in vec3 vHere;

void main() {
    float cover = needled(int(vTint.x), vTint.yzw, vHere);
    if (cover < 0.04) discard;
    oColor = vec4(cover);
}
