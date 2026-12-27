// The sea's skin on three tiles, each a sum of waves that fit on it: how high
// it is, how it leans both ways, and the square of that, from which what is
// lost where a point of the picture takes in many waves can be told.
in vec2 vUv;
ON(0) out vec4 oBase;
ON(1) out vec4 oFaces;
ON(2) out vec4 oGlow;
const int MANY = 34;
uniform vec4 uWaves[3 * MANY]; // across, along, how high, and where it is in its turn

vec4 summed(int from) {
    vec3 sum = vec3(0.0);
    for (int i = from; i < from + MANY; i++) {
        vec4 w = uWaves[i];
        float a = 6.2831853 * dot(w.xy, vUv) + w.w, s = sin(a), c = cos(a);
        // Crests are narrower than the hollows between them.
        sum.x += w.z * (c + 0.12 * cos(2.0 * a));
        sum.yz -= w.z * w.xy * (s + 0.24 * sin(2.0 * a));
    }
    // It comes as a height in tiles; a slope is the same at any size.
    return vec4(sum.x, 6.2831853 * sum.yz, 39.478418 * dot(sum.yz, sum.yz));
}

void main() {
    oBase = summed(0);
    oFaces = summed(MANY);
    oGlow = summed(2 * MANY);
}
