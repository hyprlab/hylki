// One place giving way to another. A wave of light goes out from where the
// new one was asked for: it bends and splits what is before it, and behind it
// the new place comes into focus under a sheen like a hologram's. Meanwhile
// the eye moves on into the depth, out of the one and into the other.
in vec2 vUv;
in vec2 vPart;
out vec4 oColor;

uniform sampler2D uWas;
uniform sampler2D uNow;
uniform vec4 uRoom;
uniform vec2 uVanish;
uniform vec2 uFrom;      // where the wave starts, window pixels
uniform float uReach;    // from there to the farthest corner
uniform float uFront;    // how far the wave has come, in reaches
uniform float uTurned;   // 0 to 1
uniform int uCount;
uniform vec3 uColors[8];

const float TAU = 6.2831853;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float soft(vec2 p) {
    vec2 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

vec3 account(float t) {
    float n = float(uCount);
    float at = fract(t) * n;
    int i = int(floor(at)) % uCount;
    int j = (i + 1) % uCount;
    return mix(uColors[i], uColors[j], smoothstep(0.0, 1.0, fract(at)));
}

// A bell around 0, `wide` to where it is a third.
float bell(float x, float wide) {
    x /= wide;
    return exp(-x * x);
}

// A place at a point of the window, seen from nearer by `zoom`. What lies
// past its edge is its mirror image, which only the wave's own blur shows.
vec2 spot(vec2 win, float zoom) {
    vec2 at = (uVanish + (win - uVanish) / zoom) / uRoom.xy;
    at = abs(mod(at + 1.0, 2.0) - 1.0);
    return vec2(at.x, 1.0 - at.y);
}

// Out of focus by `wide` pixels: rings of looks around the point.
vec3 blurred(sampler2D place, vec2 win, float zoom, float wide) {
    vec3 sum = texture(place, spot(win, zoom)).rgb;
    float turn = hash(gl_FragCoord.xy * 0.37) * TAU;
    for (int i = 0; i < 12; i++) {
        float k = float(i);
        float a = turn + k * 2.39996;
        sum += texture(place, spot(win + wide * sqrt((k + 1.0) / 12.0) * vec2(cos(a), sin(a)), zoom)).rgb;
    }
    return sum / 13.0;
}

vec3 split(sampler2D place, vec2 win, float zoom, vec2 by) {
    return vec3(texture(place, spot(win + by, zoom)).r,
                texture(place, spot(win, zoom)).g,
                texture(place, spot(win - by, zoom)).b);
}

void main() {
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    vec2 off = win - uFrom;
    float r = length(off);
    vec2 dir = off / max(r, 1.0);
    // Not a compass's circle: it runs ahead here and hangs back there.
    vec2 cell = off / uReach;
    float ragged = soft(cell * 3.1 + vec2(0.0, 1.7 * uTurned)) - 0.5
                 + 0.4 * (soft(cell * 8.3 - vec2(2.1 * uTurned, 0.0)) - 0.5);
    float far = r / uReach + 0.085 * ragged;
    float past = uFront - far; // above 0 the wave has gone by

    // It pushes the picture ahead of it, as a swell does.
    float swell = bell(past, 0.085);
    vec2 bent = win - dir * swell * 46.0;
    float raw = 1.0 - smoothstep(0.0, 0.46, past);
    vec3 was = split(uWas, bent, 1.0 + 0.16 * uTurned * uTurned, dir * swell * 10.0);
    float zoom = 0.90 + 0.10 * uTurned * (2.0 - uTurned);
    vec3 now = vec3(0.0);
    if (past > -0.01) {
        now = raw > 0.02 ? blurred(uNow, bent, zoom, 20.0 * raw * raw) : texture(uNow, spot(bent, zoom)).rgb;
    }

    vec3 hue = account(atan(off.y, off.x) / TAU * 2.0 + 0.25 + 0.35 * uTurned);

    // The sheen: colors that run into one another in bands along the wave,
    // as on foil that is tilted.
    float fresh = raw * raw * step(0.0, past);
    float lie = past * 5.5 + 1.1 * soft(cell * 5.0 + uTurned) + 0.5 * soft(cell * 13.0 - uTurned);
    vec3 foil = 0.5 + 0.5 * cos(TAU * (lie + vec3(0.0, 0.33, 0.67)));
    foil = mix(foil, hue, 0.35);
    float gray = dot(now, vec3(0.30, 0.59, 0.11));
    now = mix(now, mix(vec3(gray), now, 0.7) * (0.70 + 0.60 * foil) + 0.13 * foil, 0.85 * fresh);

    vec3 color = mix(was, now, smoothstep(-0.006, 0.030, past));

    // Weaker the farther it has gone, as light is.
    float power = smoothstep(-0.02, 0.10, uFront) * (1.0 - 0.40 * clamp(far, 0.0, 1.0));
    vec3 light = mix(hue, vec3(1.0), 0.62) * bell(past, 0.0055) * 0.90;
    light += hue * exp(-abs(past) / (past > 0.0 ? 0.070 : 0.028)) * 0.42;

    // Sparks it leaves, each going out in its own time.
    vec2 id = floor(win / 17.0);
    float a = hash(id + 3.7), b = hash(id + 8.1);
    if (a > 0.80) {
        vec2 at = (fract(win / 17.0) - 0.25 - 0.5 * vec2(b, hash(id + 5.3))) * 17.0;
        float size = 0.7 + 1.1 * hash(id + 1.9);
        float lit = bell(past - 0.02 - 0.24 * b * b, 0.045);
        light += mix(hue, vec3(1.0), 0.55) * exp(-dot(at, at) / (size * size)) * lit * 1.1;
    }
    light = clamp(light * power, 0.0, 1.0);
    color = 1.0 - (1.0 - color) * (1.0 - light);
    oColor = vec4(color, 1.0);
}
