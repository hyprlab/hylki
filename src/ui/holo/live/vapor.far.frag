// How far off a thing is from the key light, in two bytes.
in vec3 vAt;
in vec4 vTint;

void main() {
    // What only glows throws no shadow.
    if (int(vTint.x + 0.002) == NEON) discard;
    float z = floor(clamp(from_key(vAt).z, 0.0, 1.0) * 65535.0), high = floor(z / 256.0);
    oColor = vec4(high / 255.0, (z - high * 256.0) / 255.0, 0.0, 1.0);
}
