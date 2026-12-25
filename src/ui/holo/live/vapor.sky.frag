// The sky and the floor that mirrors it.
uniform highp sampler2D uMirror;
uniform float uTurned;   // 1 where it is drawn as the floor sees it
uniform float uProbe;    // 1 for what the chrome is to mirror

void main() {
    vec3 dir = normalize(vDir);
    if (uTurned > 0.5) dir.z = -dir.z;
    if (dir.z >= 0.0 || uTurned > 0.5) {
        oColor = out_(heaven(dir, uPixel), 1.0);
        return;
    }
    float t = uEye.z / max(-dir.z, 1e-4);
    vec2 p = uEye.xy + dir.xy * t;
    float graze = pow(1.0 - clamp(-dir.z, 0.0, 1.0), 6.0);
    vec3 light;
    if (uProbe > 0.5) {
        light = heaven(vec3(dir.xy, -dir.z), uPixel) * (0.20 + 0.60 * graze) + vec3(0.022, 0.006, 0.045);
    } else {
        vec2 at = gl_FragCoord.xy / uSize;
        // Polished, but not a mirror.
        vec3 stands = unshown(0.75 * textureLod(uMirror, at, 0.6).rgb + 0.25 * textureLod(uMirror, at, 3.0).rgb);
        light = stands * (0.17 + 0.58 * graze) + vec3(0.020, 0.005, 0.042);
        light += grid(p, t, dir, uPixel);
    }
    // Far off it is lost in what hangs over the horizon.
    light = mix(light, LOW * 0.72, 1.0 - exp(-t * t / 40000.0));
    oColor = out_(light, 1.0);
}
