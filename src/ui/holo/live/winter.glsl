// What the sun sees of the plain wood: across, up, and how near to it, 0 to 1.
const vec3 SIDE = vec3(0.90704, -0.42102, 0.0);
const vec3 UPON = vec3(-0.10399, -0.22404, 0.96902);

uniform vec4 uShaded;
vec3 from_sun(vec3 p) {
    return vec3((vec2(dot(p, SIDE), dot(p, UPON)) - uShaded.xy) / uShaded.zw, (dot(p, SUN) + 14.0) / 100.0);
}
