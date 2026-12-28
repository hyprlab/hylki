// The light, now that it is known what gets to each point: the sun on snow
// and a little way into it, on needles and through them, what comes from all
// around, the black water over its bed, and the frost in the air.
in vec3 vDir;
in vec2 vUv;
uniform highp sampler2D uBase;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uSunNow;
uniform highp sampler2D uLightNow;
uniform highp sampler3D uBlock;
uniform vec3 uEye;
uniform vec3 uUp;
uniform vec2 uSize;
uniform float uSecs;
uniform float uBright;
uniform float uTurn;
out vec4 oColor;

const float PI = 3.14159265;

vec3 unfold(vec2 e) {
    vec3 v = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) v.xy = (1.0 - abs(v.yx)) * vec2(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0);
    return normalize(v);
}

vec3 lit(ivec2 at, bool drowned) {
    vec4 place = texelFetch(uPlace, at, 0), base = texelFetch(uBase, at, 0), faces = texelFetch(uFaces, at, 0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 n = unfold(faces.xy), dir = normalize(place.xyz - uEye);
    // The light was gathered over many pictures, without the birds: theirs is
    // the shadow of this one.
    float turn = 6.2831853 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + uTurn * 0.61803399);
    vec3 beam = SUNBEAM * uBright * sun.r * past_birds(place.xyz + n * 0.003, 0.003, turn);
    if (place.w < 2.0) light.rgb *= beside_birds(place.xyz, n);
    float gloss = drowned ? min(faces.z, 0.3) : faces.z, to = dot(n, SUN), toward = max(dot(dir, SUN), 0.0);
    vec3 c;
    if (base.a >= 0.999) {
        // Snow. Light goes in, wanders from grain to grain and comes out
        // beside where it went in, red the least far: edges glow, and no
        // shade on it is hard.
        float thin = base.a - 1.0;
        vec3 wrap = max((vec3(to) + vec3(0.16, 0.22, 0.30)) / (vec3(1.0) + vec3(0.16, 0.22, 0.30)), 0.0);
        c = beam / PI * base.rgb * mix(wrap, vec3(max(to, 0.0)), 0.35);
        c += beam / PI * thin * vec3(0.30, 0.27, 0.25) * (0.35 + 0.65 * max(-to, 0.0));
        // Flat on, against the sun, every crystal throws it ahead.
        float graze = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 3.0);
        c += beam / PI * graze * pow(toward, 3.0) * max(to + 0.15, 0.0) * 0.85;
        // What goes from snow to snow in a hollow keeps its blue.
        float shut = 1.0 - faces.w;
        c += light.rgb * base.rgb * mix(vec3(1.0), vec3(0.46, 0.56, 0.72), shut);
    } else {
        float through = base.a;
        vec3 thin = base.rgb * vec3(1.55, 1.35, 0.75) * through;
        c = beam / PI * (base.rgb * max(to, 0.0) * (1.0 - 0.30 * through) + thin * max(-to, 0.0) * 0.85);
        c += beam / PI * thin * 0.10 * (1.0 - abs(to));
        vec3 pits = pow(vec3(max(faces.w, 0.0)), 1.0 / (1.0 + 2.2 * base.rgb));
        c += light.rgb * (base.rgb * pits + thin * 0.35);
        if (place.w >= 2.0) {
            // Down is lit up at its edge from behind.
            float rim = pow(1.0 - clamp(-dot(n, dir), 0.0, 1.0), 3.0);
            c += (beam / PI * pow(toward, 2.0) * 1.1 + light.rgb * 0.35) * rim * (base.rgb * 0.8 + 0.05) * faces.w;
        }
    }
    if (gloss > 0.0) {
        float rough = mix(0.62, 0.10, min(gloss, 1.0)), a = rough * rough, facing = clamp(-dot(n, dir), 0.02, 1.0);
        vec3 half_ = normalize(SUN - dir);
        float nh = max(dot(n, half_), 0.0), d = nh * nh * (a * a - 1.0) + 1.0, vh = max(dot(half_, -dir), 0.0);
        float k = a * 0.5, near = max(to, 0.0);
        float shine = a * a / (PI * d * d) * (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * 0.25 / ((near * (1.0 - k) + k) * (facing * (1.0 - k) + k));
        c += beam * near * min(shine, 3.0) * min(gloss, 1.0);
        float skim = 0.04 + 0.96 * pow(1.0 - facing, 5.0) * (1.0 - 0.75 * rough);
        c = mix(c, sun.gba, skim * min(gloss, 1.0) * (0.35 + 0.65 * faces.w));
    }
    return c;
}

// The sky, with thin clouds high up that the sun shines through.
vec3 sky(vec3 dir) {
    vec3 c = dome(dir, uBright);
    float toward = max(dot(dir, SUN), 0.0);
    vec2 q = dir.xy / (dir.z + 0.22);
    float a = textureLod(uBlock, vec3(q * vec2(0.085, 0.24) + vec2(0.0010, 0.0) * uSecs, 0.2), 0.0).b, b = textureLod(uBlock, vec3(q * vec2(0.42, 1.0) + vec2(0.0015, 0.0) * uSecs, 0.6), 0.0).g;
    float veil = smoothstep(0.42, 0.95, a + 0.38 * (b - 0.35)) * smoothstep(0.03, 0.30, dir.z);
    c = mix(c, vec3(0.70, 0.72, 0.82) + vec3(1.6, 0.95, 0.50) * uBright * (0.25 * pow(toward, 3.0) + 0.9 * pow(toward, 24.0)), 0.62 * veil);
    // Its disk, too bright to look at.
    return c + vec3(60.0, 44.0, 26.0) * uBright * smoothstep(0.99995, 0.99998, toward);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 place = texelFetch(uPlace, at, 0);
    vec3 dir = normalize(vDir);
    if (place.w < 0.5) {
        oColor = vec4(mix(sky(dir), haze(dir, uBright), exp(-max(dir.z, 0.0) * 9.0)), 1.0);
        return;
    }
    vec3 off = place.xyz - uEye;
    float far = length(off);
    dir = off / far;
    if (place.z >= 0.0 || place.w >= 2.0) {
        oColor = vec4(through_air(lit(at, false), dir, far, place.z, uBright), 1.0);
        return;
    }
    // The bed, seen through the creek's skin: bent aside by it, and darker
    // the longer the way through the water is.
    float near = -uEye.z / dir.z;
    vec3 on = uEye + dir * near;
    vec2 lean = rippled(on.xy, uSecs, near);
    vec3 up = normalize(vec3(lean, 1.0));
    float deep = min(far - near, 1.2);
    ivec2 bent = clamp(at - ivec2(lean * vec2(1.0, 0.35) * deep * 0.55 * uSize.y / (2.0 * length(uUp) * near)), ivec2(0), ivec2(uSize) - 1);
    vec4 bed = texelFetch(uPlace, bent, 0);
    if (bed.z >= 0.0 || bed.w < 0.5) {
        bent = at;
        bed = place;
    }
    vec3 c = lit(bent, true);
    float way = min(max(length(bed.xyz - uEye) - near, 0.0), 2.0);
    vec4 sun = texelFetch(uSunNow, at, 0), light = texelFetch(uLightNow, at, 0);
    vec3 left = exp(-way * vec3(2.3, 1.75, 1.65));
    c = c * left + vec3(0.010, 0.019, 0.022) * light.rgb * (1.0 - left);
    float facing = clamp(-dot(up, dir), 0.0, 1.0), back = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    c = mix(c, sun.gba, back);
    // The sun in it, broken up.
    vec3 mirrored = reflect(dir, up);
    c += SUNBEAM * uBright * sun.r * back * min(pow(max(dot(mirrored, SUN), 0.0), 420.0) * 60.0, 40.0);
    // Where it meets the bank there is a thin bright line of it.
    c = mix(c, light.rgb * 0.55, smoothstep(0.025, 0.0, way) * 0.30);
    oColor = vec4(through_air(c, dir, near, 0.0, uBright), 1.0);
}
