// The light on Medium's meadow, reckoned in one go: what pasture/light.frag
// finds out about each point, guessed from how deep in the grass it is.
uniform highp sampler3D uBlock;
uniform highp sampler2D uLit;   // how much of the sun gets past the hills
uniform vec3 uLies;             // where that begins, and how far it goes
uniform vec3 uEye;
uniform float uSecs;
// The butterflies near by: where they are, and how large a shadow each of
// them throws just now, 0 for none.
uniform vec4 uFlies[8];

const float PI = 3.14159265;

// How much of the sun they leave to a place.
float past_flies(vec3 p) {
    float sun = 1.0;
    for (int i = 0; i < 8; i++) {
        vec3 to = uFlies[i].xyz - p;
        float up = dot(to, SUN), r = uFlies[i].w;
        if (r > 0.0 && up > 0.0) sun *= 1.0 - 0.72 * smoothstep(1.25 * r + 0.01 * up, 0.35 * r, length(to - up * SUN));
    }
    return sun;
}

float sunny(vec2 p) {
    vec2 q = (p - uLies.xy) / uLies.z, edge = abs(q - 0.5);
    return mix(textureLod(uLit, q, 0.0).r, 1.0, smoothstep(0.46, 0.495, max(edge.x, edge.y)));
}

// `sun`: how much of it gets there; `open`: how much of the sky.
vec3 lit(vec3 base, vec3 n, vec3 dir, float sun, float open, float through, float gloss, bool green) {
    float to = dot(n, SUN), toward = max(dot(dir, SUN), 0.0);
    vec3 beam = SUNBEAM / PI * sun, thin = through_leaf(base, green) * through;
    vec3 c = beam * (base * max(to, 0.0) * (1.0 - 0.28 * through) + thin * (max(-to, 0.0) * (0.62 + 0.55 * toward * toward * toward) + 0.13 * (1.0 - abs(to))));
    vec3 around_ = vec3(0.115, 0.170, 0.036), sky = vec3(0.37, 0.52, 0.74);
    c += mix(around_ * 0.32, mix(around_, sky, 0.5 + 0.5 * n.z), open) * (base + 0.32 * thin);
    if (gloss > 0.0) {
        float shine = max(dot(n, normalize(SUN - dir)), 0.0), a = shine * shine;
        a *= a * a;
        c += beam * max(to, 0.0) * gloss * 0.42 * a * a;
        float skim = 1.0 - clamp(-dot(n, dir), 0.0, 1.0);
        c = mix(c, sky * open, gloss * 0.5 * (0.04 + 0.96 * skim * skim * skim * skim * skim));
    }
    return c;
}

// The curve of a film, as ultra/finish.frag has it.
vec3 shown(vec3 c) {
    c = max(mix(vec3(dot(c, vec3(0.25, 0.60, 0.15))), c, 1.10), 0.0) * 1.22;
    c = mat3(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777) * c;
    c = (c * (c + 0.0245786) - 0.000090537) / (c * (0.983729 * c + 0.4329510) + 0.238081);
    c = clamp(mat3(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602) * c, 0.0, 1.0);
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.10);
    return pow(c, vec3(1.0 / 2.2));
}
