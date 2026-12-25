// The colors and lights of a summer that never was.

// Where the sun hangs, how large it is, and the ring of light behind the bust.
const vec3 SUN = vec3(0.4457, 0.8409, 0.3069);
const float DISC = 0.200;
const vec3 RING = vec3(-7.35, 12.7, 4.05);
const float ROUND = 2.10;
// The lamp nobody sees, which the marble is lit with.
const vec3 KEY = vec3(0.3479, -0.4970, 0.7951);
// What the key light is made to see: its middle, and how far to all sides.
const vec4 LIT = vec4(-5.6, 9.0, 2.4, 5.6);

// Where a place is for the key light: across and up from 0 to 1, and depth.
vec3 from_key(vec3 p) {
    const vec3 across = vec3(0.8192, 0.5734, 0.0), up = vec3(-0.4559, 0.6513, 0.6067);
    vec3 q = p - LIT.xyz;
    return vec3(dot(q, across), dot(q, up), -dot(q, KEY)) / LIT.w * 0.5 + 0.5;
}
