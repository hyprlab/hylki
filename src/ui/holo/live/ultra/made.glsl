// What the first pass keeps of each point of the picture, for the light to be
// reckoned after: its color and how much light goes through it, which way it
// faces and how open it lies, how it moves and how the thing under its grain
// faces, and where it is and what sort of thing. All of it as the thing rests:
// what sways or swims takes its light along.
ON(0) out vec4 oBase;
ON(1) out vec4 oFaces;
ON(2) out vec4 oGlow;
ON(3) out vec4 oPlace;

const float MATTE = 1.0, SHINY = 2.0, SURFACE = 3.0;

vec2 folded(vec3 n) {
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    return n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.y < 0.0 ? -1.0 : 1.0);
}

// Where a point was in the picture before, against where it is.
vec2 moved(vec4 is, vec4 was) {
    return (is.xy / is.w - was.xy / was.w) * 0.5;
}
