// The stars, four points each. The far ones hardly move; the near specks of
// dust go by, drawn out when it goes fast.
uniform highp sampler2D uStars;
uniform float uDeep;      // how far was flown, for all but the dust
uniform vec2 uSize;      // the picture's pixels
uniform float uGone;
uniform float uTrail;    // how far is flown while a speck is looked at
uniform float uRush;
uniform float uNear;     // 1 for the specks
uniform float uSecs;
out vec2 vSpot;          // in pixels, along and across
out float vLong;         // half of how long it is drawn out
out float vCore;
out float vSpikes;
out vec3 vLight;

const float DEEP = 90.0;

vec3 heat(float t) {
    vec3 c = t < 0.5 ? mix(vec3(1.0, 0.56, 0.30), vec3(1.0, 0.92, 0.80), t * 2.0) : mix(vec3(1.0, 0.92, 0.80), vec3(0.58, 0.74, 1.0), t * 2.0 - 1.0);
    return c;
}

void main() {
    vec4 star = texelFetch(uStars, ivec2(gl_InstanceID % 1024, gl_InstanceID / 1024), 0);
    float unit = uSize.y / 900.0;
    vec2 head, tail;
    float light, core;
    vSpikes = 0.0;
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    if (uNear > 0.5) {
        float y = mod(star.z - uGone, DEEP) + 1.2;
        vec4 a = uSee * vec4(star.x, y, star.y, 1.0), b = uSee * vec4(star.x, y + uTrail, star.y, 1.0);
        if (a.w < 0.8) return;
        head = a.xy / a.w;
        tail = b.xy / b.w;
        core = 9.0 * (0.5 + star.w) / y * unit;
        light = smoothstep(DEEP, DEEP * 0.55, y) * smoothstep(1.5, 6.0, y) * (1.15 + 0.30 * uRush);
        // Smaller than a pixel it is fainter instead.
        float least = 0.85 * unit;
        if (core < least) { light *= core / least; core = least; }
        core = min(core, 2.6 * unit);
        vLight = mix(vec3(0.70, 0.80, 1.0), vec3(1.0, 0.86, 0.72), fract(star.w * 7.3)) * light;
    } else {
        // Flown toward, a star moves out from the middle, the nearer ones
        // sooner. There is no end of them: each comes up out of the dark, goes
        // some way and starts over where it was, so they are never fewer.
        float near = fract(star.w * 13.7);
        float way = fract(star.w * 31.1 + uDeep * mix(0.007, 0.028, near * near));
        float grown = exp(0.34 * (way - 0.5));
        vec3 dir = normalize(vec3(star.x * grown, 1.0, star.y * grown));
        vec4 a = uSee * vec4(dir * 900.0, 1.0);
        head = a.xy / a.w;
        tail = head;
        if (abs(head.x) > 1.05 || abs(head.y) > 1.05) return;
        // Few are bright and most are hardly there.
        float bright = star.z;
        core = (0.62 + 0.95 * bright) * unit;
        light = (0.34 + 0.95 * bright) * 1.12 * smoothstep(0.0, 0.2, way) * smoothstep(1.0, 0.8, way);
        light *= 1.0 + 0.10 * sin(uSecs * (1.1 + 2.0 * fract(star.w * 5.1)) + star.w * 60.0);
        light *= 1.0 - 0.70 * clouds(dir).a;
        vSpikes = smoothstep(0.80, 1.0, bright);
        vLight = heat(star.w) * light;
    }
    vec2 px = uSize * 0.5;
    vec2 along = (tail - head) * px;
    float far = length(along);
    vec2 way = far > 0.01 ? along / far : vec2(1.0, 0.0);
    vCore = core;
    vLong = 0.5 * far;
    // Drawn out it is as much light on more pixels.
    vLight *= mix(1.0, core * 3.0 / (core * 3.0 + far), 0.75);
    float room = core * 3.2 + vSpikes * 26.0 * unit;
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    vSpot = corner * vec2(vLong + room, room);
    vec2 middle = (head + tail) * 0.5 * px;
    gl_Position = vec4((middle + way * vSpot.x + vec2(-way.y, way.x) * vSpot.y) / px, 0.0, 1.0);
}
