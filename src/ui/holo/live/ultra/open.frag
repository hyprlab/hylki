// Before anything stands in it: open water, and its surface from below.
in vec3 vDir;
in vec2 vUv;
uniform vec3 uEye;

void main() {
    vec3 dir = normalize(vDir);
    oBase = vec4(0.0);
    oFaces = vec4(0.0);
    oGlow = vec4(0.0);
    oPlace = vec4(dir, 0.0);
    if (dir.z > 0.012) {
        float far = -uEye.z / dir.z;
        vec2 p = uEye.xy + dir.xy * far;
        // Ripples finer than the picture has points for are left out.
        float many = clamp(620.0 / far, 6.0, 34.0);
        vec3 n = normalize(vec3(leaning(p, many) * 1.25 * smoothstep(90.0, 12.0, far), -1.0));
        oFaces = vec4(n, 1.0);
        oGlow = vec4(0.0, 0.0, folded(n));
        oPlace = vec4(p, 0.0, SURFACE);
    }
}
