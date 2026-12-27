// The beach, and the land behind it.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how far from the shore, to the land
out vec4 oColor;

uniform highp sampler2D uShade;
uniform vec4 uShaded;    // what of the ground that covers: corner and size

// Somebody has walked along the water: how deep a foot went in there, and
// the sand it pushed up around itself.
float steps(vec2 p, float inland) {
    float way = 3.9 + 0.75 * sin(p.y * 0.17) + 0.35 * sin(p.y * 0.43 + 1.0);
    float along = p.y / 0.74, k = floor(along);
    float side = mod(k, 2.0) < 1.0 ? -1.0 : 1.0;
    vec2 d = vec2((fract(along) - 0.5) * 0.74 + 0.05 * (hash(vec2(k, 1.0)) - 0.5), inland - way - side * 0.13 - 0.05 * (hash(vec2(k, 2.0)) - 0.5));
    d.y += side * 0.18 * d.x;
    // A heel and the ball of a foot.
    float heel = length(d * vec2(8.5, 14.0) + vec2(0.75, 0.0)), ball_ = length(d * vec2(6.8, 10.5) - vec2(0.55, 0.0));
    float in_ = min(heel, ball_);
    return -0.030 * smoothstep(1.05, 0.55, in_) + 0.011 * smoothstep(1.7, 1.15, in_) * smoothstep(0.85, 1.1, in_);
}

// How the sand lies, in meters: humps, what wind and feet made of it, and
// smooth where water has run over it.
float lies(vec2 p, float inland, float dry, float near) {
    float broad = texture(uBlock, vec3(p / 9.7, 0.35)).a;
    float lumps = texture(uBlock, vec3(p / 2.3, 0.1)).g;
    float high = 0.120 * broad + dry * 0.050 * lumps;
    if (near > 0.0) {
        float bend = 5.0 * texture(uBlock, vec3(p / 7.0, 0.7)).b;
        float wind = sin(dot(p, vec2(5.2, 14.0)) + bend * 2.4) * smoothstep(0.42, 0.62, texture(uBlock, vec3(p / 13.0, 0.2)).b);
        high += near * dry * (0.0065 * wind + 0.022 * texture(uBlock, vec3(p / 0.62, 0.6)).g);
        high += near * steps(p, inland);
    }
    return high;
}

void main() {
    if (vAt.z < -0.4) discard;
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far;
    vec2 p = vAt.xy;
    float inland = vTint.x, near = smoothstep(75.0, 22.0, far);
    // The water has not been everywhere it could reach just now, and higher
    // up not since the tide.
    float edge = 0.055 * (texture(uBlock, vec3(p / 5.0, 0.5)).b - 0.45) + 0.020 * (texture(uBlock, vec3(p / 1.1, 0.8)).a - 0.45);
    float ago = since(p, vAt.z + 0.25 * edge);
    float soaked = max(exp(-ago * 0.30), 1.0 - smoothstep(0.17, 0.25, vAt.z + 1.3 * edge));
    float damp = max(soaked, 0.40 * (1.0 - smoothstep(0.24, 0.42, vAt.z + 2.2 * edge)));
    float dry = 1.0 - damp;

    float e = 0.025 + 0.0032 * far;
    float here = lies(p, inland, dry, near);
    vec2 slope = vec2(lies(p + vec2(e, 0.0), inland - e, dry, near) - here, lies(p + vec2(0.0, e), inland, dry, near) - here) / e;
    vec3 n = normalize(normalize(vFaces) - vec3(slope, 0.0) * exp(-far / 110.0));

    // Grains of every color, which run into one farther off.
    float grain = hash(floor(p * 190.0)) - 0.5, patches = texture(uBlock, vec3(p / 3.7, 0.2)).g, wide_ = texture(uBlock, vec3(p / 17.0, 0.6)).b;
    vec3 base = mix(vec3(0.60, 0.46, 0.32), vec3(0.79, 0.65, 0.49), 0.25 + 0.55 * patches + 0.35 * (wide_ - 0.45));
    base *= 1.0 + near * (0.22 * grain + 0.30 * (texture(uBlock, vec3(p / 0.31, 0.2)).g - 0.45));
    base = mix(base, base * vec3(0.37, 0.385, 0.42), damp);

    // What the last tide left: weed in a broken line, and shells.
    float line_ = inland - 5.0 - 0.8 * sin(p.y * 0.13 + 0.6) - 2.6 * (texture(uBlock, vec3(p.yy / 9.0, 0.3)).a - 0.45);
    float weed = smoothstep(0.55, 0.0, abs(line_)) * smoothstep(0.50, 0.63, texture(uBlock, vec3(p.x / 0.9, p.y / 1.7, 0.9)).g + 0.16 * texture(uBlock, vec3(p / 0.35, 0.4)).a);
    base = mix(base, vec3(0.055, 0.036, 0.022) + 0.05 * patches, 0.85 * weed * near);
    vec2 q = p * 2.7, cell = floor(q);
    vec3 h = vec3(hash(cell), hash(cell + 11.3), hash(cell + 23.9));
    vec2 d = fract(q) - 0.2 - 0.6 * h.xy;
    d = mat2(cos(h.z * 40.0), sin(h.z * 40.0), -sin(h.z * 40.0), cos(h.z * 40.0)) * d;
    float size = 0.045 + 0.06 * fract(h.z * 7.7), shell = length(d * vec2(1.0, 1.5)) / size;
    float some = step(h.z, 0.10 + 0.30 * smoothstep(1.2, 0.0, abs(line_)));
    vec3 hue = h.x < 0.45 ? vec3(0.90, 0.84, 0.76) : h.x < 0.7 ? vec3(0.80, 0.50, 0.42) : vec3(0.20, 0.17, 0.16);
    float whole = smoothstep(1.0, 0.85, shell) * some * near;
    base = mix(base, hue * (0.62 + 0.38 * sin(atan(d.y, d.x) * 9.0)), whole);
    n = normalize(n + whole * vec3(d / size * 0.8, 0.0));
    base *= 1.0 - 0.45 * some * near * smoothstep(1.9, 1.0, length((d + vec2(0.02, 0.03)) * vec2(1.0, 1.5)) / size) * (1.0 - whole);

    // Behind the beach things grow, and leaves lie under them.
    float grown = smoothstep(8.0, 12.5, inland + 7.0 * (texture(uBlock, vec3(p / 11.0, 0.9)).a - 0.5));
    vec3 litter = mix(vec3(0.085, 0.052, 0.026), vec3(0.24, 0.155, 0.075), texture(uBlock, vec3(p / 0.8, 0.4)).g);
    base = mix(base, mix(litter, vec3(0.055, 0.085, 0.018), smoothstep(0.42, 0.60, patches)), grown);

    float shade = textureLod(uShade, (p - uShaded.xy) / uShaded.zw, 1.0).a;
    float open = 1.0 - 0.86 * shade;
    // As low as the sun is, each hump has a light side and a dark one.
    float facing = clamp((dot(n, uSun) + 0.045) * 2.5, 0.0, 1.35);
    vec3 light = base * (SUNLIGHT * open * facing * 0.76 + SKYLIGHT * (0.66 + 0.34 * n.z));
    // Now and then a grain of quartz throws the sun back.
    float spark = step(0.9965, hash(floor(p * 95.0) + 3.0)) * near * dry * open;
    light += SUNLIGHT * 0.55 * spark * pow(max(dot(dir, uSun), 0.0), 2.0);

    // The film of water on the sand holds the sky until it has sunk in.
    float film = exp(-ago * 3.2) + 0.30 * soaked;
    float cosine = max(-dir.z, 0.02);
    float shine = (0.04 + 0.96 * pow(1.0 - cosine, 4.0)) * min(film, 1.0) * 0.92;
    // From afar the wet edge is a hair wide, and would be one bright line.
    shine *= 1.0 - 0.85 * crowns(far);
    vec3 r = reflect(dir, normalize(vec3(-slope * 0.22, 1.0)));
    r.z = max(r.z, 0.02);
    vec4 c = clouds(r);
    light = mix(light, sky(r) * (1.0 - c.a) + c.rgb, shine);
    light += SUNLIGHT * film * open * 0.45 * pow(max(dot(r, uSun), 0.0), 160.0);

    // Foam that was left behind: a line where the wave turned back, and
    // lace on the way down that sinks away.
    vec2 now = turn_of(p.y);
    float crest = REST + RUNS * strength(now.x, p.y), up = now.y - UP;
    float left = smoothstep(0.014, 0.002, abs(vAt.z + 0.12 * edge - crest + 0.004)) * smoothstep(-0.02, 0.05, up) * exp(-max(up, 0.0) * 2.6);
    float lace = step(0.0, up) * smoothstep(crest, crest - 0.02, vAt.z) * exp(-ago * 9.0) * step(1e-4, ago) * 0.42;
    vec2 foam = foam_at(p, max(left * 0.80, lace), smoothstep(26.0, 14.0, far)) * smoothstep(90.0, 40.0, far);
    light = mix(light, foam_light(foam.y, open), 0.78 * foam.x);
    oColor = vec4(shown(airy(light, off, 5200.0)), 1.0);
}
