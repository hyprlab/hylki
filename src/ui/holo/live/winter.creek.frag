// The creek over its bed: slow black water that shows the woods on their head.
in vec3 vAt;
in vec4 vTint;           // how deep it is
uniform highp sampler2D uMirror;

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec2 lean = rippled(vAt.xy, uSecs, far);
    vec3 n = normalize(vec3(lean, 1.0));
    float facing = clamp(-dot(n, dir), 0.0, 1.0), back = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    vec2 at = gl_FragCoord.xy / uSize + lean * vec2(0.12, 0.20);
    // That picture was taken already: back to about the light it was made of.
    vec3 c = textureLod(uMirror, clamp(at, 0.002, 0.998), 0.0).rgb;
    c = c * c * (0.75 + 0.90 * c);
    float way = min(vTint.x / max(-dir.z, 0.06), 2.0);
    vec3 left = exp(-way * vec3(2.3, 1.75, 1.65));
    vec3 light = vec3(0.010, 0.019, 0.022) * around(vec3(0.0, 0.0, 1.0)) * (1.0 - left);
    light = mix(light, c, back);
    float sun = sun_at(vAt, 0.05, 8).x;
    light += SUNBEAM * uBright * sun * back * min(pow(max(dot(reflect(dir, n), SUN), 0.0), 420.0) * 60.0, 40.0);
    // Where it meets the bank there is a thin bright line of it.
    float rim = smoothstep(0.025, 0.0, way) * 0.30, hides = 1.0 - (1.0 - back) * dot(left, vec3(0.333)) * (1.0 - rim);
    light = mix(light, around(vec3(0.0, 0.0, 1.0)) * 0.55, rim);
    oColor = vec4(filmed(airy(light / hides, off)) * hides, hides);
}
