// The planet and its rings, reckoned for each pixel: the ball is round and
// the rings are sharp from however near.
in vec3 vDir;
out vec4 oColor;

uniform highp sampler2D uFace;
uniform highp sampler2D uRing;
uniform vec4 uBall;      // where it is, and how large
uniform vec3 uAxis;

vec4 ring(float r, float lod) {
    if (r < INNER - 0.1 || r > OUTER + 0.1) return vec4(0.0);
    return textureLod(uRing, vec2((r - INNER) / (OUTER - INNER), 0.5), lod);
}

// The rings where this ray goes through them: their light, how much they
// cover, and how far off that is.
vec4 rings(vec3 dir, vec3 star, out float way) {
    float lean = dot(dir, uAxis);
    way = dot(uBall.xyz, uAxis) / lean;
    if (way <= 0.0) return vec4(0.0);
    vec3 q = (dir * way - uBall.xyz) / uBall.w;
    float r = length(q);
    if (r < INNER - 0.1 || r > OUTER + 0.1) return vec4(0.0);
    // Seen from the side a pixel takes in more of them.
    vec3 out_ = q / r;
    float wide = way * uPixel / uBall.w;
    float foot = wide * mix(1.0, 1.0 / max(abs(lean), 0.02), abs(dot(normalize(dir - uAxis * lean), out_)));
    float lod = log2(max(foot / (OUTER - INNER) * 2048.0, 1.0));
    vec4 c = ring(r, lod);
    // Of a pixel at an edge only a part is in them.
    c.a *= clamp((OUTER - r) / foot + 0.5, 0.0, 1.0) * clamp((r - INNER) / foot + 0.5, 0.0, 1.0);
    vec3 to = normalize(star - q * uBall.w);
    float above = sign(dot(to, uAxis)) * sign(-lean);
    float back = max(dot(dir, to), 0.0);
    float light = above > 0.0 ? 0.42 + 0.30 * abs(dot(to, uAxis)) : 0.20 + 0.25 * (1.0 - c.a);
    light += 0.6 * pow(back, 7.0) * (1.0 - c.a);
    // Grains gather and drift apart on their way round.
    float round_ = atan(dot(out_, cross(uAxis, normalize(cross(uAxis, vec3(0.0, 1.0, 0.0))))), dot(out_, normalize(cross(uAxis, vec3(0.0, 1.0, 0.0)))));
    float grain = block(vec3(r * 9.0, 0.9 * cos(round_ + uSecs * 0.02), 0.9 * sin(round_ + uSecs * 0.02))).g;
    light *= 0.88 + 0.24 * grain;
    // The shadow of the planet.
    float along = dot(q, to);
    if (along < 0.0) {
        float off = length(q - to * along);
        light *= mix(0.030, 1.0, smoothstep(0.985, 1.015 + 0.02 * -along, off));
    }
    return vec4(c.rgb * c.rgb * STARLIGHT * light * 1.55 + account(0.2) * 0.012, c.a);
}

void main() {
    vec3 dir = normalize(vDir);
    vec3 star = uStar - uBall.xyz;
    float b = dot(dir, uBall.xyz);
    float off = length(uBall.xyz - dir * b);
    if (off > uBall.w * (OUTER + 0.1)) discard;

    float way;
    vec4 disc = rings(dir, star, way);
    // Light and how much of the dark behind is left.
    vec3 c = vec3(0.0);
    float left = 1.0;
    if (way > b) {
        c = disc.rgb * disc.a;
        left = 1.0 - disc.a;
    }

    float pixel = b * uPixel;
    float in_ = clamp((uBall.w - off) / pixel + 0.5, 0.0, 1.0);
    vec3 at = dir * (b - sqrt(max(uBall.w * uBall.w - off * off, 0.0)));
    vec3 n = normalize(at - uBall.xyz);
    vec3 to = normalize(star - n * uBall.w);
    float sun = dot(n, to), sees = max(-dot(n, dir), 0.0);
    if (in_ > 0.0) {
        // Where that is on its map; it turns.
        vec3 east = normalize(cross(uAxis, vec3(0.0, 1.0, 0.0))), north = cross(uAxis, east);
        float up = dot(n, uAxis);
        vec2 map = vec2(atan(dot(n, north), dot(n, east)) / TAU - uSecs / 420.0, asin(clamp(up, -1.0, 1.0)) / (0.5 * TAU) + 0.5);
        float lod = log2(max(pixel / uBall.w / TAU * 2048.0 / max(sees, 0.12), 1.0));
        vec4 face = textureLod(uFace, map, lod);
        // A little higher or lower, and so lighter on one side.
        float lift = textureLod(uFace, map + vec2(0.0016, 0.0), lod).a - face.a;
        vec3 base = face.rgb * face.rgb;
        // The shadow the rings throw on it.
        float reach = -up / dot(to, uAxis);
        float dark = 0.0;
        if (reach > 0.0) dark = ring(length(n + to * reach), 2.0 + 2.0 * reach).a;
        float day = smoothstep(-0.10, 0.22, sun) * max(0.12 + 0.88 * sun, 0.0);
        vec3 dusk = mix(vec3(1.0, 0.34, 0.16), vec3(1.0), smoothstep(0.0, 0.34, sun));
        vec3 lit = base * STARLIGHT * dusk * day * (1.0 - 0.88 * dark) * clamp(1.0 + 5.0 * lift, 0.4, 1.6) * 1.45;
        // Its limb is darker, and there is a skin of air over it.
        lit *= 0.45 + 0.55 * pow(sees, 0.45);
        float skin = pow(1.0 - sees, 3.2);
        lit += vec3(0.16, 0.50, 0.85) * skin * smoothstep(-0.16, 0.5, sun) * 0.85;
        // The clouds of gas light the night a little.
        lit += base * mix(gas(0.8), gas(0.2), 0.5 - 0.5 * n.x) * 0.035 + gas(0.25) * skin * 0.030;
        c = mix(c, lit, in_);
        left *= 1.0 - in_;
    }
    // The air past its edge.
    vec3 rim = normalize(dir * b - uBall.xyz);
    float air = exp(-max(off - uBall.w, 0.0) / (uBall.w * 0.016)) * (1.0 - in_);
    c += vec3(0.16, 0.50, 0.85) * air * smoothstep(-0.12, 0.6, dot(rim, to)) * 0.55;

    if (way <= b) {
        c = c * (1.0 - disc.a) + disc.rgb * disc.a;
        left *= 1.0 - disc.a;
    }
    oColor = vec4(shown(c), 1.0 - left);
}
