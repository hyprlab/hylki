// The two pictures the sun has of the wood: one of what is near, and a wider
// one.
uniform highp sampler2D uShade;
uniform highp sampler2D uShadeFar;
uniform mat4 uFromSun;
uniform mat4 uFromSunFar;

vec2 as_sun(mat4 from, vec3 p) {
    return (from * vec4(p, 1.0)).xy * 0.5 + 0.5;
}

bool within(vec2 q) {
    return all(lessThan(abs(q - 0.5), vec2(0.495)));
}

// Whether the sun gets to a place; past both pictures about half of it does.
float sunny(vec3 p) {
    float own = dot(p, SUN);
    vec2 q = as_sun(uFromSun, p);
    if (within(q)) return textureLod(uShade, q, 0.0).r > own + 0.08 ? 0.0 : 1.0;
    q = as_sun(uFromSunFar, p);
    if (within(q)) return textureLod(uShadeFar, q, 0.0).r > own + 0.25 ? 0.0 : 1.0;
    return 0.5;
}
