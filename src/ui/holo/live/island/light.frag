// The light, now that it is known what gets to each point: the last of the
// sun on leaves and through them, what falls from the sky, the water with
// all that lies under it and all it mirrors, and the haze between.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform highp sampler2D uUnder;
uniform vec3 uEye;
uniform vec3 uAhead;
uniform vec3 uRight;
uniform vec3 uUp;
uniform vec2 uSize;
uniform highp sampler3D uBlock;
uniform float uSecs;
out vec4 oColor;

const float PI = 3.14159265;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

// The sun itself, dimmed by the clouds before it.
vec3 disc(vec3 dir, float covers) {
    float off = dot(dir, SUN);
    return vec3(62.0, 43.0, 23.0) * smoothstep(0.999880, 0.999940, off) * pow(1.0 - 0.8 * covers, 2.0)
        // What of its light the air and the clouds around it throw on.
        + vec3(1.0, 0.60, 0.27) * (5.5 * pow(max(off, 0.0), 9000.0) + 1.5 * pow(max(off, 0.0), 2600.0) + 0.42 * pow(max(off, 0.0), 420.0));
}

vec3 land(ivec2 at, vec4 place, vec3 dir, float far) {
    vec4 base = texelFetch(uBase, at, 0), faces = texelFetch(uFaces, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 n = unfold(faces.xy);
    float gloss = faces.z, through = max(base.a, 0.0), to = dot(n, SUN), toward = max(dot(dir, SUN), 0.0);
    bool ground = base.a < 0.0;
    vec3 beam = SUNBEAM * sun.r * (ground ? -base.a : 1.0);
    // Out on the small island one sees the shaded side of whole crowns: what
    // gets through one leaf there, the leaves behind it have kept.
    float crowns = ground || through <= 0.0 ? 0.0 : smoothstep(170.0, 235.0, far);
    beam *= 1.0 - 0.84 * crowns;
    light.rgb *= 1.0 - 0.45 * crowns;
    // Light that goes through a leaf leaves its blue there, and is thrown on
    // ahead: seen against the sun they glow.
    vec3 thin = (base.rgb * vec3(1.90, 1.65, 0.42) + vec3(0.016, 0.014, 0.0)) * through;
    vec3 c = beam / PI * (base.rgb * max(to, 0.0) * (1.0 - 0.25 * through) + thin * max(-to, 0.0) * (0.75 + 1.10 * pow(toward, 6.0)));
    c += beam / PI * thin * 0.12 * (1.0 - abs(to));
    // Grains stand up into light that only grazes the ground.
    if (ground) c += beam / PI * base.rgb * 0.030 * (0.4 + 1.6 * pow(toward, 4.0));
    vec3 pits = pow(vec3(max(faces.w, 0.0)), 1.0 / (1.0 + 2.0 * base.rgb));
    c += light.rgb * (base.rgb * pits + thin * 0.35);
    if (gloss > 0.0) {
        float facing = clamp(-dot(n, dir), 0.02, 1.0);
        if (ground) {
            // A film of water holds the sky until it has sunk in.
            float back = (0.02 + 0.98 * pow(1.0 - facing, 5.0)) * smoothstep(0.02, 0.55, gloss);
            vec3 way = reflect(dir, n);
            way.z = max(way.z, 0.01);
            vec4 over = clouds(way, 2.0);
            vec3 above = mix(dome(way) * (1.0 - over.a) + over.rgb, sun.gba, clamp(light.a, 0.0, 1.0));
            c = mix(c, above, back);
            float shine = pow(max(dot(way, SUN), 0.0), 350.0) * (1.0 - over.a);
            c += SUNBEAM * sun.r * back * shine * 6.0;
        } else {
            float rough = mix(0.62, 0.30, min(gloss, 1.0)), a = rough * rough;
            vec3 half_ = normalize(SUN - dir);
            float nh = max(dot(n, half_), 0.0), d = nh * nh * (a * a - 1.0) + 1.0, vh = max(dot(half_, -dir), 0.0), k = a * 0.5, near = max(to, 0.0);
            float shine = a * a / (PI * d * d) * (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * 0.25 / ((near * (1.0 - k) + k) * (facing * (1.0 - k) + k));
            c += beam * near * min(shine, 2.0) * min(gloss, 1.0);
            float skim = 0.04 + 0.96 * pow(1.0 - facing, 5.0) * (1.0 - 0.80 * rough);
            c = mix(c, sun.gba, skim * min(gloss, 1.0) * (0.30 + 0.70 * faces.w));
        }
    }
    return c;
}

float gFar;

vec4 beneath(vec2 uv) {
    uv = clamp(uv, 0.002, 0.998);
    vec4 c = textureLod(uUnder, uv, 0.0), one = texelFetch(uUnder, ivec2(uv * vec2(textureSize(uUnder, 0))), 0);
    // At the end of the bed that is some of it mixed with none at all.
    if (abs(c.a - one.a) > 1.5) c = one;
    if (c.a < 50.0) return c;
    // Farther off than it is drawn: sand all the way to the reef, and beyond
    // that no bed that one could see.
    float deep = 8.6 + 40.0 * smoothstep(560.0, 900.0, gFar);
    vec3 light = SUNBEAM * SUN.z * vec3(1.40, 1.50, 1.66) + SKYFALL * vec3(3.14, 3.45, 3.52);
    return vec4(vec3(0.600, 0.520, 0.405) * light / PI * exp(-deep * vec3(0.300, 0.052, 0.045)), deep);
}

vec3 water(ivec2 at, vec4 place, vec3 dir, float far) {
    vec4 base = texelFetch(uBase, at, 0), faces = texelFetch(uFaces, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 n = unfold(faces.xy);
    gFar = far;
    float lost = max(base.r, 1e-5), deep = faces.z, front = faces.w, heave = base.b, cosine = max(-dir.z, 0.001);
    vec2 slope = -n.xy / n.z;

    // Down through it: how the skin leans moves what is seen below, by about
    // a quarter of that for each meter it is down.
    vec2 ahead = normalize(uAhead.xy), side = normalize(uRight.xy);
    vec2 moves = vec2(dot(slope, side), dot(slope, ahead) * cosine) * 0.25 * min(deep, 3.0) / (far * 2.0 * length(uUp)) * vec2(uSize.y / uSize.x, 1.0);
    vec4 bed_ = beneath(vUv - moves);
    if (bed_.a < 0.012) bed_ = beneath(vUv);
    float d = max(bed_.a + place.z, 0.0), steep = sqrt(1.0 - (1.0 - cosine * cosine) / 1.777), way = min(d / steep, 60.0);
    // Just under its edge the sand is as wet as beside it.
    vec3 c = bed_.rgb * mix(vec3(0.40, 0.385, 0.375), vec3(1.0), smoothstep(-0.02, 0.50, d));
    c *= exp(-way * vec3(0.330, 0.050, 0.044));
    vec3 lit_ = SKYFALL * vec3(0.95, 1.05, 1.05) + SUNBEAM * SUN.z * 0.20 * sun.r;
    c += vec3(0.0035, 0.150, 0.190) * lit_ * (1.0 - exp(-way * vec3(0.30, 0.150, 0.130)));

    // The front of a wave stands against the light, which comes through it
    // green where it is thin.
    float stands = clamp(front * 2.2, 0.0, 1.0) * smoothstep(0.03, 0.12, heave);
    c = mix(c, vec3(0.040, 0.340, 0.300) * (0.35 + 1.9 * heave) * (0.8 + 1.2 * pow(max(dot(dir, SUN), 0.0), 2.0)), 0.60 * stands);

    // What it mirrors. Waves too small to see make it rough: seen low, those
    // that lean to the eye hide the others, and it mirrors less than a flat
    // sheet would.
    float wide = sqrt(lost), facing = max(dot(-dir, n), 0.0);
    facing = 0.5 * (facing + sqrt(facing * facing + 0.0012));
    float back = 0.02 + 0.98 * pow(1.0 - min(facing, 1.0), 5.0 * exp(-2.69 * wide)) / (1.0 + 22.7 * pow(wide, 1.5));
    // Near by one looks into it, as through a filter for a lens.
    back *= mix(0.50, 1.0, smoothstep(14.0, 130.0, far));
    vec3 mirrored = reflect(dir, n);
    mirrored.z = abs(mirrored.z) + 0.55 * wide;
    mirrored = normalize(mirrored);
    vec3 above = mix(sky(mirrored, clamp(log2(wide * 260.0), 0.0, 6.0)), sun.gba, clamp(light.a, 0.0, 1.0));
    c = mix(c, above, back);

    // The sun in every ripple that leans the right way: how many do, by how
    // rough it is there.
    vec3 h = normalize(SUN - dir);
    vec2 off = h.xy / h.z + slope;
    float vary = lost * 0.5 + 0.00016;
    float some = exp(-dot(off, off) / (2.0 * vary)) / (2.0 * PI * vary);
    float shines = 0.02 + 0.98 * pow(1.0 - max(dot(h, -dir), 0.0), 5.0);
    float glint = some * shines / (4.0 * max(facing, 0.03) * h.z * h.z * h.z * h.z);
    vec4 before = clouds(SUN, 3.0);
    c += SUNBEAM * 0.55 * min(glint, 9.0) * sun.r * pow(1.0 - before.a, 2.0) * (1.0 - clamp(light.a, 0.0, 1.0)) * mix(0.62, 1.0, smoothstep(14.0, 130.0, far));

    // Foam throws all of it back: white, in the colors of the hour.
    float body = base.a;
    vec3 foam = 0.86 * (SKYFALL * (0.82 + 0.18 * body) + SUNBEAM * sun.r / PI * (0.10 + 0.22 * body * max(dot(normalize(vec3(-slope * 2.5, 1.0)), SUN) + 0.35, 0.0)));
    foam *= 0.70 + 0.30 * body;
    return mix(c, foam, 0.94 * base.g);
}

// Frigatebirds that hang in the wind, each on a round of its own, and beat
// their wings once in a while.
vec3 birds(vec3 c, vec3 dir) {
    for (int i = 0; i < 5; i++) {
        float k = float(i), own = fract(k * 0.618 + 0.21), pace = 0.075 + 0.045 * own, a = uSecs * pace * (i == 2 ? -1.0 : 1.0) + k * 2.4;
        vec3 mid = vec3(-34.0 + 62.0 * fract(k * 0.382 + 0.1), 215.0 + 75.0 * own, 47.0 + 26.0 * fract(k * 0.77));
        vec2 round_ = vec2(19.0 + 13.0 * own, 13.0 + 12.0 * fract(k * 0.29 + 0.4));
        vec3 at = mid + vec3(round_ * vec2(cos(a), sin(a)) + 5.0 * vec2(sin(0.37 * a + k), cos(0.53 * a)), 2.6 * sin(0.71 * a + 1.7 * k)) - uEye;
        float off = length(at);
        vec3 to = at / off;
        if (dot(to, dir) < 0.9998) continue;
        vec3 side = normalize(cross(to, vec3(0.0, 0.0, 1.0))), up = cross(side, to), d = (dir - to) * off / 1.25;
        // It leans into its turn, and is seen more or less from the side.
        float lean = 0.42 * cos(a) + 0.10 * sin(uSecs * 0.6 + k * 3.0), wide = mix(0.45, 1.0, abs(cos(a + 0.6)));
        vec2 p = mat2(cos(lean), -sin(lean), sin(lean), cos(lean)) * vec2(dot(d, side), dot(d, up));
        float beats = smoothstep(0.55, 0.85, sin(uSecs * 0.31 * (0.7 + own) + k * 1.9)), beat = beats * sin(uSecs * (6.5 + 2.0 * own) + k);
        float x = abs(p.x) / wide, soft = 0.5 * off * 2.0 * length(uUp) / uSize.y / 1.25 + 0.004;
        // Up from the shoulder to the wrist, and out and down from there.
        float wing = (0.16 + 0.34 * beat) * sin(min(x * 2.6, 1.57)) - (0.24 + 0.10 * beat) * smoothstep(0.42, 1.0, x) * x;
        float thick = 0.060 * pow(max(1.0 - x, 0.0), 0.7);
        float some = smoothstep(soft, -soft, abs(p.y - wing) - thick) * smoothstep(1.0, 0.94, x);
        some = max(some, smoothstep(soft, -soft, length(p * vec2(mix(3.4, 9.0, wide), 12.0)) / 12.0 - 0.083));
        c = mix(c, through_air(vec3(0.030, 0.024, 0.026) + 0.05 * SKYFALL, dir, off * 2.0, 60.0), 0.92 * some);
    }
    return c;
}

// Out where the lagoon ends the swell of the open sea breaks on the reef: a
// white line, higher here and lower there, that comes and goes.
vec3 breakers(vec3 c, vec3 dir, float far) {
    if (dir.y < 0.2 || abs(dir.z) > 0.02) return c;
    for (int i = 0; i < 2; i++) {
        float off = (i < 1 ? 760.0 : 700.0) / dir.y;
        if (off > far) continue;
        vec2 at = uEye.xy + dir.xy * off;
        float t = uSecs * 0.05 + float(i) * 0.37, x = at.x / 210.0;
        // Each part of it has its own waves.
        float swell = textureLod(uBlock, vec3(x * 0.31, 0.21 * float(i), t * 0.5), 0.0).b;
        float ragged = textureLod(uBlock, vec3(x * 2.3, t, 0.4), 0.0).g + 0.5 * textureLod(uBlock, vec3(x * 7.1, t * 2.1, 0.8), 0.0).g;
        float high = 2.1 * smoothstep(0.50, 0.74, swell) * smoothstep(0.25, 1.15, ragged), z = uEye.z + dir.z * off, soft = 0.5 * off * 2.0 * length(uUp) / uSize.y;
        float some = smoothstep(-soft, soft, high - z) * smoothstep(-soft, soft, z) * smoothstep(0.0, 0.5, high);
        vec3 foam = SKYFALL * vec3(0.72, 0.66, 0.60) + SUNBEAM * 0.040 * (0.5 + 0.8 * pow(max(dot(dir, SUN), 0.0), 4.0));
        c = mix(c, through_air(foam, dir, off, 1.0), 0.66 * some * (0.20 + 0.80 * smoothstep(0.0, 0.8, z)));
    }
    return c;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    vec3 dir = normalize(vDir);
    if (place.w < 0.5) {
        vec4 over = clouds(dir, 0.0);
        vec3 c = dome(dir) * (1.0 - over.a) + disc(dir, over.a) + over.rgb;
        oColor = vec4(birds(breakers(c, dir, 1e6), dir), 1.0);
        return;
    }
    vec3 off = place.xyz - uEye;
    float far = length(off);
    dir = off / far;
    vec3 c = place.w > 2.95 ? water(at, place, dir, far) : land(at, place, dir, far);
    oColor = vec4(breakers(through_air(c, dir, far, max(place.z, 0.0)), dir, far), 1.0);
}
