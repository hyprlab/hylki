// The lagoon of the Vacation theme. The sky, the shore and the bottom are
// plates; the water between them is worked out here: it leans in small waves,
// mirrors the evening, lets the reef be seen through it and throws a web of
// light on it. The maps' blue is how much a thing gives to the wind.
uniform sampler2D uReef;
uniform sampler2D uHeight; // how high the bed lies, a half the waterline

const float ACROSS = 0.60086;              // tan(31 degrees)
const vec2 PITCH = vec2(0.99619, -0.08716); // 5 degrees down
const float EYE = 5.6;                      // meters over the water
const vec3 SUN = vec3(0.40564, 0.91108, 0.07324); // 4.2 degrees up, 24 to the right
const vec3 GOLD = vec3(1.0, 0.74, 0.40);

vec2 lean(vec2 p) {
    vec2 a = texture(uWater, p / 21.0 + uTime * vec2(-24.0, -30.0)).rg - 0.5;
    vec2 b = texture(uWater, p.yx / 7.7 + uTime * vec2(-58.0, 34.0)).gr - 0.5;
    vec2 c = texture(uWater, p / 2.9 + uTime * vec2(70.0, -110.0)).rg - 0.5;
    return a * 0.26 + b * 0.24 + c * 0.20;
}

float web(vec2 p) {
    float a = texture(uWater, p / 5.3 + uTime * vec2(31.0, 22.0)).b;
    float b = texture(uWater, p.yx / 6.1 + uTime * vec2(-27.0, 19.0)).b;
    return min(a, b);
}

float bed(float g) {
    float v = g * 2.0 - 1.0;
    return sign(v) * v * v * 8.0;
}

vec3 heaven(vec2 at) {
    float up = clamp((0.43 - at.y) / 0.43, 0.0, 1.0);
    return clouds(at, vec2(0.040, 0.0) * (0.10 + up), 6.0);
}

vec3 water(vec2 at, vec3 ray, float t, float h) {
    vec2 p = ray.xy * t;
    float swell = 0.030 + 0.030 * sin(TAU * (uTime * 85.0) + 0.06 * p.y + 0.5 * sin(p.x * 0.11));
    float depth = max(swell - h, 0.0);
    vec2 s = lean(p) * mix(0.25, 1.0, smoothstep(0.0, 0.9, depth));

    // The bottom, bent, under its web of light, and the water's own color.
    vec2 bent = at + s * vec2(1.0, 0.45) * min(depth, 2.2) * 0.42 / t;
    vec3 ground = texture(uReef, bent).rgb;
    ground = max(mix(vec3(dot(ground, vec3(0.30, 0.59, 0.11))), ground, 1.75), 0.0);
    float light = web(p + s * 2.0) * exp(-0.20 * depth) * smoothstep(0.02, 0.5, depth);
    ground *= 0.80 + 1.7 * light * exp(-t / 70.0);
    float through = depth * 1.75;
    vec3 under = ground * vec3(1.0, 0.95, 0.88) * exp(-through * vec3(0.46, 0.105, 0.040));
    under += vec3(0.0, 0.40, 0.62) * (1.0 - exp(-through * 0.30));

    // What it mirrors: the sky, and what stands on the far shore.
    vec3 n = normalize(vec3(-s, 1.0));
    float facing = max(dot(n, -ray), 0.0);
    float shine = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    vec3 up = reflect(ray, n);
    up.z = abs(up.z) + 0.004;
    vec2 there = seen(up, ACROSS, PITCH);
    vec3 mirrored = textureLod(uSky, vec2(there.x, abs(there.y)), 3.0).rgb;
    mirrored = mix(mirrored, vec3(0.42, 0.36, 0.60), fall(-0.9, 0.0, there.y) * 0.7);
    float shore = textureLod(uMaps, there, 3.0).r * smoothstep(60.0, 160.0, t);
    mirrored = mix(mirrored, textureLod(uLand, there, 3.0).rgb * 0.85, shore * 0.85);
    vec3 color = mix(under, mirrored, min(shine, 0.74));

    // The sun, broken up on every wave that leans the right way.
    vec3 between = normalize(SUN - ray);
    vec2 miss = s + between.xy / between.z;
    float even = 0.0011 + 0.0040 * smoothstep(10.0, 220.0, t);
    float glint = exp(-dot(miss, miss) / (2.0 * even));
    color += GOLD * glint * mix(1.15, 0.85, smoothstep(20.0, 300.0, t));

    // Foam where it runs out on the sand, and lines of it coming in.
    float lace = texture(uWater, p / 3.7 + s * 0.6).b * 1.5 + 0.35 * texture(uWater, p / 1.3).b;
    float run = fall(0.0, 0.10, abs(depth - 0.035)) * (0.45 + 0.9 * lace);
    // No wave comes in as a straight line, or whole.
    vec2 torn = texture(uWater, p / 17.0 + uTime * vec2(3.0, 5.0)).rg - 0.5;
    float coming = sin(24.0 * sqrt(depth) + TAU * uTime * 85.0 + 7.0 * torn.x);
    run += smoothstep(0.55, 1.0, coming) * fall(0.10, 0.42, depth) * smoothstep(-0.12, 0.22, torn.y)
         * smoothstep(0.25, 0.75, lace) * 0.55;
    color = mix(color, vec3(1.0, 0.91, 0.84), clamp(run, 0.0, 0.88) * exp(-t / 120.0));
    return mix(color, textureLod(uSky, vec2(at.x, 0.36), 4.0).rgb, 0.55 * (1.0 - exp(-t / 1500.0)));
}

void main() {
    vec2 win = vec2(vUv.x, 1.0 - vUv.y) * uRoom.xy;
    vec2 at = plate(win, vec2(0.86, 0.5));
    // Palms are near and stand before what is far.
    vec3 maps = texture(uMaps, at).rgb;
    vec3 ray = way(at, ACROSS, PITCH);
    float t = ray.z < -0.0004 ? EYE / -ray.z : 14000.0;
    float off = mix(t, 24.0, smoothstep(0.05, 0.25, maps.b));
    vec2 on = at + vec2(sway() * 0.055 / (off + 4.0), 0.0);

    // The wind in the palms: the crowns ride it, the fronds flutter.
    float give = texture(uMaps, on).b;
    float ride = sin(TAU * uTime * 101.0 + on.x * 9.0) + 0.5 * sin(TAU * uTime * 173.0 + on.x * 23.0 + on.y * 11.0);
    vec2 leaf = on + vec2(ride * 0.0026, 0.0008 * sin(TAU * uTime * 260.0 + on.x * 70.0)) * give * give * 2.2;
    maps = texture(uMaps, on).rgb;
    float land = smoothstep(0.04, 0.96, texture(uMaps, leaf).r);
    vec3 shore = texture(uLand, leaf).rgb;

    vec3 sky = heaven(at);
    vec2 sun = seen(SUN, ACROSS, PITCH);
    vec2 away = (at - sun) * vec2(WIDE, 1.0);
    float far = length(away);
    sky += vec3(1.0, 0.86, 0.55) * (fall(0.0255, 0.0285, far) * 0.75 + 0.30 * exp(-far * 13.0));
    sky += vec3(1.0, 0.62, 0.34) * 0.15 * beams(away, 1.0) * fall(0.06, 0.95, far) * smoothstep(0.02, 0.12, far);

    vec3 color = sky;
    if (ray.z < -0.0004) {
        vec3 seat = way(on, ACROSS, PITCH);
        float reach = EYE / max(-seat.z, 0.0004);
        float h = bed(texture(uHeight, on).r);
        color = mix(sky, water(on, seat, reach, h), smoothstep(0.0004, 0.0016, -ray.z));
        // The swell runs up the sand and leaves it dark.
        vec2 p = seat.xy * reach;
        float swell = 0.030 + 0.030 * sin(TAU * (uTime * 85.0) + 0.06 * p.y + 0.5 * sin(p.x * 0.11));
        float sand = step(-0.03, h) * (1.0 - smoothstep(0.02, 0.10, maps.b));
        shore *= mix(1.0, 0.70, sand * fall(0.05, 0.11, h));
        land *= 1.0 - sand * smoothstep(0.0, 0.022, swell - h);
    }
    color = mix(color, shore, land);
    // The low sun lies over everything.
    color += GOLD * 0.15 * exp(-far * 2.6) * (1.0 - color * 0.6);
    put(color);
}
