// Bare rock in hard light: aTint has how light it is, how deep it lies, how
// much ice there is, and 1 for the moon.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;
in vec3 vOwn;
in float vWhich;
in float vClear;
in mat3 vRound;
out vec4 oColor;

float bumps(vec3 p, float lod) {
    return textureLod(uBlock, p, max(lod - 1.4, 0.0)).g * 0.6 + textureLod(uBlock, p * 2.7 + 0.3, lod).g * 0.4;
}

void main() {
    bool moon = vTint.w > 0.5;
    vec3 n = normalize(vFaces);
    vec3 dir = normalize(vAt);
    // The grain, no finer than can be made out.
    float scale = moon ? 2.3 : 0.75;
    float near = length(dFdx(vOwn)) + length(dFdy(vOwn));
    float lod = log2(max(near * scale * 2.7 * 64.0 * 0.7, 1.0));
    vec3 p = vOwn * scale + vWhich;
    float h = bumps(p, lod), e = max(0.010, near * scale);
    vec3 slope = vec3(bumps(p + vec3(e, 0.0, 0.0), lod), bumps(p + vec3(0.0, e, 0.0), lod), bumps(p + vec3(0.0, 0.0, e), lod)) - h;
    slope = vRound * slope / e * (moon ? 0.022 : 0.050);
    n = normalize(n - (slope - n * dot(slope, n)));

    vec3 to = normalize(uStar - vAt);
    // Dust sends light back evenly: the edge of a full moon is no darker.
    float sun = max(dot(n, to), 0.0), sees = max(-dot(n, dir), 0.0);
    float lit = sun * mix(1.0, 2.0 / (sun + sees + 0.35), moon ? 0.35 : 0.25);
    vec3 rock = moon ? mix(vec3(0.10, 0.095, 0.105), vec3(0.44, 0.41, 0.38), vTint.x)
                     : mix(vec3(0.075, 0.055, 0.050), vec3(0.30, 0.235, 0.20), vTint.x);
    rock *= 0.72 + 0.56 * h;
    rock = mix(rock, vec3(0.62, 0.76, 0.88), vTint.z);
    float open = mix(0.35, 1.0, vTint.y);
    vec3 c = rock * STARLIGHT * lit * 1.9 * mix(0.6, 1.0, open);
    // What the clouds and the planet send into the shade.
    vec3 left_ = mix(gas(0.2), vec3(0.35), 0.5), right_ = mix(gas(0.8), vec3(0.35), 0.5);
    c += rock * open * (right_ * (0.10 + 0.14 * max(n.x, 0.0)) + left_ * 0.16 * max(-n.x, 0.0));
    c += gas(side_of(dir)) * pow(1.0 - sees, 4.0) * 0.045 * open;
    vec3 half_ = normalize(to - dir);
    c += STARLIGHT * vTint.z * pow(max(dot(n, half_), 0.0), 40.0) * 0.8;
    oColor = vec4(shown(c) * vClear, vClear);
}
