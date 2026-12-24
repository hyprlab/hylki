// The shell of the lounge: a long dome of glass in ribs of copper.
const vec3 HUB = vec3(0.0, 3.2, 0.55);
const vec3 SPAN = vec3(7.4, 7.6, 4.5);

float shell(vec3 p) {
    vec3 q = (p - HUB) / SPAN;
    float r = length(q);
    return r * (r - 1.0) / max(length(q / SPAN), 1e-3);
}
