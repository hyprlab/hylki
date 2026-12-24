// The last pass: the lens the room is seen through. Light splits into the
// accounts' own colors toward the edges, and along the ring that sweeps out
// from the paper as the window turns into the room. The colors' weights add
// up to white, so with no split this is the picture untouched.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform sampler2D uScene;
uniform vec4 uRoom;
uniform vec2 uCenter;     // of the ring, window pixels
uniform float uSplit;     // pixels at the window's corner
uniform vec3 uRing;       // radius, width, strength
uniform int uTaps;
uniform vec3 uWeights[8];
uniform int uCount;
uniform vec3 uColors[8];

vec3 around(float angle) {
    float n = float(uCount);
    float at = fract(angle / 6.2831853 + 0.5) * n;
    int i = int(floor(at)) % uCount;
    int j = (i + 1) % uCount;
    return mix(uColors[i], uColors[j], smoothstep(0.0, 1.0, fract(at)));
}

void main() {
    if (uSplit < 0.01 && uRing.z < 0.001) {
        oColor = vec4(texelFetch(uScene, ivec2(gl_FragCoord.xy), 0).rgb, 1.0);
        return;
    }
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    vec2 off = win - uCenter;
    float r = length(off);
    vec2 dir = off / max(r, 1.0);
    float reach = 0.5 * length(uRoom.xy);

    float band = (r - uRing.x) / uRing.y;
    float crest = exp(-band * band) * uRing.z;
    // The ring bends what is under it, as a ripple in glass does.
    float push = -band * crest * 34.0;
    float split = uSplit * pow(clamp(r / reach, 0.0, 1.5), 1.4) + crest * 26.0;

    vec3 color = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        if (i >= uTaps) break;
        float t = float(i) / float(uTaps - 1) - 0.5;
        vec2 at = win + dir * (push + t * 2.0 * split);
        vec2 uv = vec2(at.x / uRoom.x, 1.0 - at.y / uRoom.y);
        color += uWeights[i] * texture(uScene, clamp(uv, 0.0, 1.0)).rgb;
    }
    // Added, the ring's color is lost on a white window, so there it tints.
    vec3 hue = around(atan(off.y, off.x));
    float bright = dot(color, vec3(0.30, 0.59, 0.11));
    color = mix(color, color * (0.25 + 0.95 * hue), crest * crest * 0.80 * bright);
    color += hue * crest * crest * 0.50 * (1.0 - 0.85 * bright);
    oColor = vec4(color, 1.0);
}
