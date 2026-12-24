// The whole window, or the part of it in uPart (x, y, w, h of 0..1, y up).
in vec2 aPos;
uniform vec4 uPart;
out vec2 vUv;
out vec2 vPart;

void main() {
    vPart = aPos;
    vUv = uPart.xy + aPos * uPart.zw;
    gl_Position = vec4(vUv * 2.0 - 1.0, 0.0, 1.0);
}
