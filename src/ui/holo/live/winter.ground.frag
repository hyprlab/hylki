// The snow on the ground: soft, wavy where the wind went over it, and with
// every grain of it a crystal.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how deep a foot went in, how much sun gets down there, how open it is

void main() {
    vec3 off = vAt - uEye;
    float far = length(off), near = smoothstep(20.0, 3.0, far);
    vec3 dir = off / far, n = normalize(vFaces);
    // Fine waves across the wind, and grains.
    vec2 w = turn(0.5) * vAt.xy;
    vec2 wave = grain(vec3(w * vec2(0.55, 1.9), 0.3)).ga - 0.45, small = grain(vec3(w * vec2(2.3, 5.2), 0.7)).ga - 0.45;
    n = normalize(n + near * vec3(0.26 * wave + 0.17 * small, 0.0) + 0.16 * near * (grain(vAt * 14.0).gar - vec3(0.45)));
    // Lumps where some fell from the boughs, and where the snow broke.
    float lumps = smoothstep(0.60, 0.74, grain(vec3(vAt.xy * 1.9, 0.5)).g) * (1.0 - vTint.z) + 0.8 * vTint.x;
    n = normalize(n + lumps * 0.9 * (grain(vAt * 5.5).gar - vec3(0.45)) * near);
    vec2 sunny = sun_at(vAt, 0.050);
    float sun = sunny.x * vTint.y, through = sunny.y * mix(1.0, vTint.y, 0.5);
    float open = vTint.z * (1.0 - 0.55 * vTint.x);
    vec3 light = snowy(n, dir, open, sun, through * 0.55);
    // Looked at along itself, against the sun, it shines.
    float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 4.0), toward = max(dot(dir, SUN), 0.0);
    light += SUNLIGHT * uBright * sun * graze * pow(toward, 3.0) * 0.30;
    light += crystals(vAt, dir, far, sun);
    // Needles and scales of cones the trees let fall.
    vec2 q = vAt.xy * 17.0, cell = floor(q), h = hash2(cell);
    vec2 d = turn(h.x * TAU) * (fract(q) - 0.3 - 0.4 * h);
    float litter = smoothstep(0.045, 0.02, abs(d.y)) * step(abs(d.x), 0.06 + 0.12 * h.y) * step(0.90 + 0.10 * smoothstep(0.55, 0.85, vTint.z), hash(cell + 2.2)) * smoothstep(13.0, 6.0, far);
    light = mix(light, light * vec3(0.16, 0.11, 0.08), litter * 0.85);
    oColor = vec4(shown(airy(light, off)), 1.0);
}
