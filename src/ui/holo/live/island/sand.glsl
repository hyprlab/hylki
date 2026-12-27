// The beach: how it lies, what the water has done to it, and of what colors
// it is. Needs uBlock, uSkins, shore.glsl.
const float LACE = 0.0, TROD = 1.0, RIPPLE = 2.0, FIBER = 3.0, CROWNS = 4.0;

// How long ago water was there, how much of it is still in the sand, how dark
// that is for it, and how much of it stands on top.
struct Wet { float ago, soaked, damp, film; };

Wet wetted(vec2 p, float z) {
    // The water has not been everywhere it could reach just now, and higher
    // up not since the tide.
    float edge = 0.055 * (textureLod(uBlock, vec3(p / 5.0, 0.5), 0.0).b - 0.45) + 0.020 * (textureLod(uBlock, vec3(p / 1.1, 0.8), 0.0).a - 0.45);
    float ago = since(p, z + 0.25 * edge);
    float soaked = max(exp(-ago * 0.30), 1.0 - smoothstep(0.17, 0.25, z + 1.3 * edge));
    float damp = max(soaked, 0.45 * (1.0 - smoothstep(0.24, 0.42, z + 2.2 * edge)));
    return Wet(ago, soaked, damp, exp(-ago * 3.0) + 0.24 * soaked * exp(-ago * 0.8));
}

float filmed(vec2 p, float z) {
    return z > 0.45 ? 0.0 : wetted(p, z).film;
}
