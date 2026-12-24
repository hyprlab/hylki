in vec3 vAt;

void main() {
    float z = clamp((vAt.z - LOW) / 16.0, 0.0, 1.0) * 65535.0;
    float high = floor(z / 256.0);
    oColor = vec4(high / 255.0, (z - high * 256.0) / 255.0, 0.0, 1.0);
}
