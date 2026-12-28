// A part of a bird, on that bird's square, as the sun sees it.
in vec3 aPos3;
in vec4 aTint;
uniform vec4 uIs[3];
uniform int uBends;      // 1 for a skin, which is held in several places
uniform vec4 uHeld[33];
uniform int uWhich;

void main() {
    vec4 p = vec4(aPos3, 1.0);
    vec4 is[3] = vec4[3](uIs[0], uIs[1], uIs[2]);
    if (uBends > 0) {
        float up = floor(aTint.w) / 255.0 * 10.0;
        int k = min(int(up), 9);
        for (int r = 0; r < 3; r++) is[r] = mix(uHeld[3 * k + r], uHeld[3 * k + 3 + r], up - float(k));
    }
    vec3 to = (vec3(dot(is[0], p), dot(is[1], p), dot(is[2], p)) - uBirds[uWhich].xyz) / uBirds[uWhich].w;
    gl_Position = vec4(dot(to, CAST_X), dot(to, CAST_Y), -dot(to, SUN), 1.0);
}
