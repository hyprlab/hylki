// The water's skin: where it is, how it leans, and the foam on it. light.frag
// makes water of that.
in vec3 vAt;
in vec2 vShore;
uniform vec3 uEye;
uniform highp sampler3D uBlock;
uniform highp sampler2DArray uSkins;

// One size of its waves: how they lean, and what the picture has no points
// for goes to `lost`.
vec2 waved(highp sampler2D tile, vec2 at, float much, inout float lost) {
    vec4 w = texture(tile, at);
    lost += much * much * max(w.w - dot(w.yz, w.yz), 0.0);
    return much * w.yz;
}

void main() {
    vec3 off = vAt - uEye;
    float far = length(off), o = vShore.x, y = vAt.y;
    vec2 p = vAt.xy;
    float deep = vAt.z - bed(p);
    // How much of the water a point of the picture takes in the long way, for
    // what is finer than that along the foam.
    float covers = max(length(dFdx(p)), length(dFdy(p)));
    if (deep < 0.0) discard;
    bool shallows = o < 24.0 && far < 260.0;
    // Gusts ruffle it here and leave it smooth there, and in the shallows
    // there is little of any.
    float gust = 0.55 * texture(uBlock, vec3(p / 340.0 + 0.004 * uSecs, 0.3)).b + 0.45 * texture(uBlock, vec3(p * vec2(1.0, 0.45) / 97.0 - 0.006 * uSecs, 0.7)).a;
    gust = mix(0.42, 1.38, smoothstep(0.30, 0.68, gust));
    float calm = 0.30 + 0.70 * smoothstep(0.02, 0.9, deep);
    // Within the reef, out from the beach, it lies nearly smooth: a mirror for
    // the hills.
    calm *= 1.0 - 0.42 * smoothstep(45.0, 110.0, far);
    float lost = 0.00012;
    vec2 slope = waved(uWaves0, p / TILES.x, calm, lost) + waved(uWaves1, p / TILES.y, calm * mix(1.0, gust, 0.5), lost) + waved(uWaves2, p / TILES.z, calm * gust, lost);
    float heave = 0.0, front = 0.0, cover = 0.0, body = 0.0;
    if (shallows) {
        float e = 0.03 + 0.0012 * far;
        heave = surge(o, y);
        float rise = (surge(o + e, y) - surge(o - e, y)) / (2.0 * e), along = (surge(o, y + e) - surge(o, y - e)) / (2.0 * e), fades = exp(-far / 140.0);
        slope += fades * (rise * vec2(0.86, -0.86 * vShore.y) + vec2(0.0, along));
        front = rise * fades;
    }
    if (shallows && far < 210.0) {
        // Foam: on a wave from where it falls over, trailing off behind it,
        // and as the edge of what runs up the sand.
        vec2 w = wave_at(o, y), now = turn_of(y);
        float ragged = textureLod(uBlock, vec3(p / 3.1, 0.02 * uSecs), log2(covers * 64.0 / 3.1) - 0.5).g - 0.45, large = textureLod(uBlock, vec3(p / 9.0, 0.03 * uSecs), log2(covers * 64.0 / 9.0) - 0.5).b - 0.45;
        float falls = smoothstep(5.6, 2.6, o + 5.0 * ragged - 2.4 * (strength(w.x, y) - 0.6) + 4.0 * large);
        float top = falls * smoothstep(-0.040, -0.008, w.y + 0.02 * ragged) * smoothstep(0.055, 0.004, w.y + 0.11 * ragged);
        float behind = falls * step(0.0, w.y) * exp(-w.y * 6.0) * 0.62;
        float up = smoothstep(UP + 0.08, UP - 0.12, now.y);
        float edge_ = smoothstep(0.050, 0.004, deep + 0.050 * ragged) * (0.80 + 0.20 * smoothstep(0.02, 0.10, now.y));
        float sheet = smoothstep(2.2, -0.4, o) * 0.60 * exp(-now.y * 2.3);
        cover = max(max(top, behind), max(edge_ * mix(0.56, 0.98, up), sheet));
        // Long since it broke there is still a thread of it here and there.
        cover = max(cover, 0.20 * smoothstep(9.0, 2.0, o) * smoothstep(0.42, 0.66, large + 0.5));
        // Whole where it is thick, and lace where little is left of it. What
        // runs back draws it out along its way.
        vec2 q = p + 0.35 * vec2(large, ragged) + vec2(0.05, 0.02) * uSecs * 0.15;
        q.x += 0.16 * o * (1.0 - up);
        float net = 0.62 * texture(uSkins, vec3(q / 2.10, LACE)).r + 0.38 * texture(uSkins, vec3(q.yx / 0.83 + 0.3, LACE)).r;
        float bubbles = texture(uSkins, vec3(p / 0.37, LACE)).a;
        body = clamp((net + 1.25 * cover - 0.98) * 1.9, 0.0, 1.0);
        cover = smoothstep(0.0, 0.42, body) * min(cover * 2.2, 1.0) * exp(-far / 190.0);
        cover *= mix(1.0, 0.72 + 0.42 * bubbles, smoothstep(40.0, 15.0, far));
        body = max(body, 0.9 * top * cover);
        cover *= smoothstep(0.0, 0.006, deep);
    }
    oBase = vec4(lost, clamp(cover, 0.0, 1.0), heave, body);
    oFaces = vec4(deep, front, 0.0, -3.0);
    // What is mirrored is not what lies behind the wave.
    oGlow = vec4(0.0, 0.0, folded(normalize(vec3(-slope, 1.0))));
    oPlace = vec4(vAt, 3.0);
}
