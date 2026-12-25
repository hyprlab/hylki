// The light of a short day: a low sun between the trees, a blue sky above
// them, and air full of fine snow.
const vec3 SUN = vec3(0.4080, 0.8790, 0.2470);
const vec3 SIDE = vec3(0.90704, -0.42102, 0.0);
const vec3 UPON = vec3(-0.10399, -0.22404, 0.96902);
const vec3 SUNLIGHT = vec3(3.00, 1.92, 1.02);
const vec3 SKYLIGHT = vec3(0.215, 0.372, 0.765);

// What the sun sees: across, up, and how near to it, 0 to 1.
uniform vec4 uShaded;
vec3 from_sun(vec3 p) {
    return vec3((vec2(dot(p, SIDE), dot(p, UPON)) - uShaded.xy) / uShaded.zw, (dot(p, SUN) + 14.0) / 100.0);
}
