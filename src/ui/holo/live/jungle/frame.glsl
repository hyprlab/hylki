// The way from what faces `n` to the world.
mat3 framed(vec3 n) {
    vec3 side = normalize(abs(n.z) < 0.9 ? cross(vec3(0.0, 0.0, 1.0), n) : cross(vec3(1.0, 0.0, 0.0), n));
    return mat3(side, cross(n, side), n);
}
