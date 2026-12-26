// How a thing leans out from the slope it stands on.
mat3 standing(vec4 how) {
    vec2 lean = vec2(floor(how.z) / 1000.0, fract(how.z)) * 2.0 - 1.0;
    vec3 up = vec3(lean, sqrt(max(1.0 - dot(lean, lean), 0.0)));
    vec3 side = normalize(vec3(up.z, 0.0, -up.x));
    return mat3(side, cross(up, side), up);
}

// And with its own turn.
mat3 turned(vec4 place, mat3 stands) {
    float c = cos(place.w), s = sin(place.w);
    return stands * mat3(c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0);
}
