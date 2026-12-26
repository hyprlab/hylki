// The bed and what grows on it, near enough to be looked at. Soft ones give
// way to the swell.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;
uniform mat4 uSee;
uniform vec2 uShift;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places, or -1 for the bed itself
uniform float uSecs;
uniform float uBefore;   // the moment of the last picture
out vec3 vRest;          // where it is with nothing moving
out vec3 vFaces;
out vec4 vTint;
flat out float vHue;
out vec3 vOn;            // where on the thing itself, in meters
out vec3 vOut;           // which way it faces there
flat out mat3 vTurn;     // from there to the world
out vec4 vIs;
out vec4 vWas;

vec2 sway(float secs, float own, vec2 at) {
    return vec2(sin(0.95 * secs + 0.5 * at.x + 0.35 * own) + 0.35 * sin(2.1 * secs + 1.3 * own + at.y), 0.7 * cos(0.75 * secs + 0.6 * at.y + 0.3 * own) + 0.3 * sin(1.7 * secs + 2.0 * own));
}

void main() {
    vRest = aPos3;
    vFaces = aNormal;
    vOut = aNormal;
    vTint = aTint;
    vHue = -1.0;
    vOn = aPos3;
    vTurn = mat3(1.0);
    vec3 is = aPos3, was = aPos3;
    if (uFirst >= 0) {
        ivec2 at = ivec2((uFirst + gl_InstanceID) % 1024, (uFirst + gl_InstanceID) / 1024 * 2);
        vec4 place = texelFetch(uPlaces, at, 0);
        vec4 how = texelFetch(uPlaces, at + ivec2(0, 1), 0);
        // It leans out from the slope it stands on.
        vec2 lean = vec2(floor(how.z) / 1000.0, fract(how.z)) * 2.0 - 1.0;
        vec3 up = vec3(lean, sqrt(max(1.0 - dot(lean, lean), 0.0)));
        vec3 side = normalize(vec3(up.z, 0.0, -up.x));
        mat3 stands = mat3(side, cross(up, side), up);
        float c = cos(place.w), s = sin(place.w);
        vTurn = stands * mat3(c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0);
        vec3 p = aPos3 * how.x;
        vRest = place.xyz + vTurn * p;
        float t = how.w * max(aPos3.z, 0.0), own = 6.2831853 * aPos3.x + 4.0 * aPos3.y;
        float far = how.x * (t * t * 0.42 + 0.035 * t);
        is = vRest + stands * vec3(far * sway(uSecs, own, place.xy), 0.0);
        was = vRest + stands * vec3(far * sway(uBefore, own, place.xy), 0.0);
        vFaces = vTurn * aNormal;
        vHue = how.y;
        vOn = p + 7.0 * fract(how.y * 3.7);
    }
    vIs = uSee * vec4(is, 1.0);
    vWas = uSee * vec4(was, 1.0);
    gl_Position = vIs + vec4(uShift * vIs.w, 0.0, 0.0);
}
