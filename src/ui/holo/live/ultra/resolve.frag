// The edges: each picture is taken from a little beside the last, and all of
// them together are one that is finer than any. What moves takes only that
// along which was the same spot of the same thing: anything else would trail
// behind it.
in vec2 vUv;
uniform highp sampler2D uNow;
uniform highp sampler2D uWas;
uniform highp sampler2D uFaces;
uniform highp sampler2D uPlace;
uniform highp sampler2D uPlaceWas;
uniform float uFresh;
uniform vec2 uShift;
uniform vec3 uEye;
out vec4 oColor;

// One point that is no number would be spread by the glow, and flash up as a
// black patch.
vec3 sound(vec3 c) {
    return any(isnan(c)) || any(isinf(c)) ? vec3(0.0) : c;
}

vec3 squeezed(vec3 c) {
    c = sound(c);
    return c / (1.0 + max(c.r, max(c.g, c.b)));
}

vec3 loosened(vec3 c) {
    return c / max(1.0 - max(c.r, max(c.g, c.b)), 1e-3);
}

// The picture before, read a little sharper than in between.
vec3 before(vec2 uv, vec2 size) {
    vec2 p = uv * size, mid = floor(p - 0.5) + 0.5, f = p - mid;
    vec2 a = f * (-0.5 + f * (1.0 - 0.5 * f)), b = 1.0 + f * f * (-2.5 + 1.5 * f), c = f * (0.5 + f * (2.0 - 1.5 * f)), d = f * f * (-0.5 + 0.5 * f);
    vec2 w = b + c, to = c / w;
    vec2 p0 = (mid - 1.0) / size, p1 = (mid + to) / size, p3 = (mid + 2.0) / size;
    vec4 sum = vec4(textureLod(uWas, vec2(p1.x, p0.y), 0.0).rgb, 1.0) * w.x * a.y;
    sum += vec4(textureLod(uWas, vec2(p0.x, p1.y), 0.0).rgb, 1.0) * a.x * w.y;
    sum += vec4(textureLod(uWas, p1, 0.0).rgb, 1.0) * w.x * w.y;
    sum += vec4(textureLod(uWas, vec2(p3.x, p1.y), 0.0).rgb, 1.0) * d.x * w.y;
    sum += vec4(textureLod(uWas, vec2(p1.x, p3.y), 0.0).rgb, 1.0) * w.x * d.y;
    return max(sound(sum.rgb / sum.a), 0.0);
}

// How much of what the picture before had at `uv` is `place`, a spot on
// something that went `pace` points since. `thin` is the color of the nearest
// point that had it, and whether there was one: things finer than a point are
// now in this one and now in the next.
float same(vec2 uv, vec2 size, vec4 place, float pace, out vec4 thin) {
    vec2 p = uv * size - 0.5, f = fract(p);
    ivec2 low = ivec2(floor(p)), from = ivec2(-1);
    // What sways is known by where it is at rest, an animal by where it is.
    float wide = (1.6 + (place.w >= 2.0 ? 1.5 * pace : 0.0)) * length(place.xyz - uEye) / size.y, sum = 0.0, best = 1.0;
    for (int i = 0; i < 16; i++) {
        ivec2 to = ivec2(i % 4, i / 4) - 1, q = clamp(low + to, ivec2(0), ivec2(size) - 1);
        vec4 was = texelFetch(uPlaceWas, q, 0);
        if (floor(was.w) != floor(place.w)) continue;
        float off = place.w < 0.5 ? 0.0 : length(was.xyz - place.xyz) / wide;
        vec2 by = max(1.0 - abs(vec2(to) - f), 0.0);
        sum += smoothstep(1.5, 1.0, off) * by.x * by.y;
        off = 0.6 * off + 0.2 * length(vec2(to) - f);
        if (off < best) {
            best = off;
            from = q;
        }
    }
    thin = from.x < 0 ? vec4(0.0) : vec4(squeezed(texelFetch(uWas, from, 0).rgb), 1.0);
    return sum;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy), size = textureSize(uNow, 0);
    vec3 now = squeezed(texelFetch(uNow, at, 0).rgb), sum = vec3(0.0), squares = vec3(0.0), soft = vec3(0.0);
    vec2 shift = 0.5 * uShift * vec2(size);
    float all = 0.0;
    for (int i = 0; i < 9; i++) {
        ivec2 to = ivec2(i % 3, i / 3) - 1;
        vec3 c = squeezed(texelFetch(uNow, clamp(at + to, ivec2(0), size - 1), 0).rgb);
        sum += c;
        squares += c * c;
        vec2 off = vec2(to) - shift;
        float w = exp(-1.9 * dot(off, off));
        soft += c * w;
        all += w;
    }
    soft /= all;
    vec4 place = texelFetch(uPlace, at, 0);
    vec2 moves = texelFetch(uFaces, at, 0).xy, uv = vUv - moves;
    if (uFresh > 0.5 || any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
        oColor = vec4(loosened(soft), 1.0);
        return;
    }
    vec3 mean = sum / 9.0, wide = sqrt(max(squares / 9.0 - mean * mean, 0.0)) * 1.35 + 0.002;
    vec4 thin;
    float pace = length(moves * vec2(size)), kept = mix(1.0, same(uv, vec2(size), place, pace, thin), smoothstep(0.02, 0.20, pace));
    // Shadows and what one sees through go by over things that stand still:
    // there the color tells. Grain is less than that and of the same hue, and
    // where all is in fine pieces they do not add up to the same twice.
    vec2 one = 0.75 / vec2(size);
    vec3 around_ = 0.25 * (squeezed(textureLod(uWas, uv + one, 0.0).rgb) + squeezed(textureLod(uWas, uv - one, 0.0).rgb) + squeezed(textureLod(uWas, uv + vec2(one.x, -one.y), 0.0).rgb) + squeezed(textureLod(uWas, uv + vec2(-one.x, one.y), 0.0).rgb));
    float bright = length(mean) + 0.03, other = length(around_) + 0.03, pieces = 0.35 * length(wide) / bright;
    float stirs = max(smoothstep(0.12, 0.32, length(mean - around_) / bright - pieces), smoothstep(0.05, 0.16, length(mean / bright - around_ / other) - pieces)) * smoothstep(0.5, 0.1, pace);
    bool flows = FLOWS && place.w > 2.9;
    if (flows) {
        // Waves go on where their surface stays. Near by they go a point or
        // more from one picture to the next, and what was is of little use.
        // Farther off a point takes in more of the water than they cross.
        vec3 off = place.xyz - uEye;
        float covers = dot(off, off) / (max(abs(off.z), 0.1) * float(size.y));
        stirs = mix(1.0, 0.28, smoothstep(0.015, 0.20, covers));
        now = soft;
    }
    vec3 was = clamp(squeezed(before(uv, vec2(size))), mean - wide, mean + wide);
    vec3 settled = mix(was, mix(now, soft, 0.6 * stirs), max(0.075 + 0.10 * min(pace, 1.0), 0.75 * stirs));
    vec3 bare = mix(soft, clamp(thin.rgb, mean - wide, mean + wide), 0.6 * thin.a);
    if (GROWS && place.w >= 1.0 && place.w < 2.0) {
        // Blades finer than a point: which of them it shows is another one
        // each time, but all of them there sway much alike. The faster they
        // do, the less it goes back, or it would smear them.
        bare = mix(was, soft, 0.28 + 0.22 * smoothstep(1.0, 4.0, pace));
    }
    oColor = vec4(loosened(mix(bare, settled, kept)), 1.0);
}
