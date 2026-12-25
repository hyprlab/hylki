// The hills: dark faces in a net of light.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how far it is to the three edges, and a number

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far, n = normalize(vFaces);
    vec3 wide = max(fwidth(vTint.xyz), 1e-4);
    // As much light as the line has, however thin it is on the picture.
    const float LINE = 0.055;
    vec3 half_ = max(vec3(LINE), wide * 0.75);
    vec3 on = smoothstep(half_ + wide * 0.75, half_ - wide * 0.75, vTint.xyz) * min(LINE / half_, 1.0);
    float net = max(max(on.x, on.y * 0.55), on.z);
    vec3 glow3 = exp(-vTint.xyz * 1.5);
    float glow = max(max(glow3.x, glow3.z), glow3.y * 0.6);
    float sun = max(dot(n, SUN), 0.0), open = 0.5 + 0.5 * n.z;
    vec3 c = mix(vec3(0.045, 0.010, 0.11), vec3(0.115, 0.022, 0.21), vTint.w) * (0.55 + 0.9 * open);
    c += vec3(0.55, 0.10, 0.26) * sun * 0.30 + vec3(0.03, 0.05, 0.13) * max(dot(n, KEY), 0.0);
    // The floor glows up at their feet.
    c += vec3(0.13, 0.015, 0.12) * exp(-vAt.z * 0.35);
    vec3 hue = mix(vec3(0.10, 0.78, 1.15), vec3(1.15, 0.14, 0.85), smoothstep(1.0, 17.0, vAt.z + far * 0.06));
    c += hue * (net * 1.55 + glow * 0.085);
    c = mix(c, mix(LOW, MID, 0.28) * 0.92, 1.0 - exp(-far * far / 42000.0));
    oColor = out_(c, 0.0);
}
