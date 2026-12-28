// What grows on the meadow, colored and lit point by point of its meshes:
// blades and petals are so small that no more is to be seen of them.
in vec3 aPos3;
in vec3 aNormal;
in vec4 aTint;           // what it is and which, how far across, how open, how far along
uniform mat4 uSee;
uniform highp sampler2D uPlaces;
uniform int uFirst;      // of the table's places
out vec3 vColor;

// The color of a thing, how it shines, and how much light goes through it:
// pasture/coat.frag without its ribs and veins.
vec3 coat(int kind, float which, float v, float t, float hue, float own, out float gloss, out float through) {
    vec3 base = mix(DARK[kind], PALE[kind], which);
    gloss = 0.1;
    through = 0.6;
    if (kind == BLADE) {
        bool dead = which > 0.915;
        base = dead ? DEAD * (0.55 + 0.75 * own) : grassy(which / 0.90, clamp(hue + 0.30 * (own - 0.5), 0.0, 1.0));
        base = mix(base * vec3(1.35, 1.12, 1.10), base, smoothstep(0.0, 0.30, t));
        if (!dead && own > 0.45) base = mix(base, DEAD * 0.9, 0.8 * smoothstep(0.80, 0.98, t + 0.35 * (own - 0.62)));
        gloss = dead ? 0.20 : 0.42;
        through = dead ? 0.55 : 0.90;
    } else if (kind == LEAF) {
        base *= mix(vec3(0.82, 0.94, 1.25), vec3(1.25, 1.05, 0.72), hue);
        gloss = 0.38;
        through = 0.75;
    } else if (kind == STEM) {
        base = mix(base, vec3(0.150, 0.060, 0.034), 0.45 * step(0.62, which) * smoothstep(0.9, 0.2, t));
        through = 0.30;
    } else if (kind == STRAW) {
        base = mix(mix(grassy(0.7, hue), PALE[STRAW], 0.35 + 0.50 * which), PALE[STRAW], 0.65 * t);
        through = 0.45;
    } else if (kind == SEED) {
        base = mix(mix(DARK[SEED], PALE[SEED], 0.35 + 0.65 * own), vec3(0.330, 0.165, 0.180), 0.50 * smoothstep(0.45, 0.9, which));
        base = mix(base, base * vec3(0.80, 1.05, 0.62), 0.6 * step(which, 0.22)) * mix(0.75, 1.20, t);
    } else if (kind == DAISY) {
        base = mix(base * vec3(0.90, 0.92, 0.76), base, smoothstep(0.0, 0.30, t));
    } else if (kind == BUTTERCUP) {
        base = mix(base * vec3(0.86, 0.62, 0.6), base, smoothstep(0.02, 0.40, t));
        gloss = 0.6;
        through = 0.5;
    } else if (kind == POPPY) {
        // Creased like paper that was folded up.
        base *= 0.80 + 0.30 * fract(sin(v * 37.0 + own * 91.0) * 7.3);
        base = mix(base, base * vec3(1.05, 1.7, 1.2), 0.35 * smoothstep(0.72, 1.0, t));
        float blot = smoothstep(0.32, 0.10, t) * step(0.30, own);
        base = mix(base, vec3(0.014, 0.006, 0.014), blot);
        through = mix(1.0, 0.1, blot);
    } else if (kind == CORNFLOWER || kind == SAGE) {
        base = mix(kind == SAGE ? base * 0.8 : vec3(0.120, 0.040, 0.420), base, smoothstep(0.05, 0.45, t));
        if (kind == SAGE) base = mix(base, vec3(0.110, 0.055, 0.060), 0.7 * step(0.90, own));
        through = 0.7;
    } else if (kind == CLOVER) {
        base = mix(mix(base, vec3(0.62, 0.50, 0.46), 0.65), base, smoothstep(0.15, 0.80, t));
    } else if (kind == PARSLEY) {
        base = mix(vec3(0.42, 0.52, 0.20), base, 0.35 + 0.65 * t);
    } else if (kind == HEART) {
        base = mix(base, vec3(0.420, 0.380, 0.030), 0.5 * smoothstep(0.65, 1.0, t));
        through = 0.15;
    } else if (kind == DARKS) {
        base = which > 0.70 ? mix(vec3(0.070, 0.045, 0.022), vec3(0.190, 0.130, 0.070), own) : mix(DARK[DARKS], PALE[DARKS], t);
        through = 0.1;
    }
    return base;
}

void main() {
    int count = uFirst + gl_InstanceID, kind = int(aTint.x);
    ivec2 cell = ivec2(count % 1024, count / 1024 * 2);
    vec4 place = texelFetch(uPlaces, cell, 0), how = texelFetch(uPlaces, cell + ivec2(0, 1), 0);
    mat3 turn = turned(place, standing(how));
    vec3 off = turn * (aPos3 * how.x), at = place.xyz + off, n = turn * aNormal;
    if (how.w > 0.0) {
        vec2 blows = gust(place.xy);
        at += bent(off, blows, (kind == BLADE ? 5.0 * fract(aTint.x * 13.0) : 0.0) + how.y, how.w, uSecs);
        n += vec3(DOWNWIND * 0.5, 0.35) * blows.x * smoothstep(0.05, 0.40, off.z);
    }
    n = normalize(n);
    vec3 dir = at - uEye;
    float far = length(dir);
    dir /= far;
    if (dot(n, dir) > 0.0) n = -n;
    // Where blades are no wider than a point of the picture, each would
    // flicker as it sways if it were not much like the ones beside it.
    float alike = smoothstep(2.5, 16.0, far);
    if (kind <= SEED) n = normalize(mix(n, vec3(-0.10, -0.30, 0.95), 0.72 * alike));

    float which = clamp((fract(aTint.x) - 0.02) / 0.94, 0.0, 1.0), own = fract(which * 17.3 + how.y * 5.1), gloss, through;
    if (kind == BLADE) which = mix(which, which > 0.915 ? 0.78 : 0.42, 0.75 * alike);
    vec3 base = coat(kind, which, aTint.y, aTint.w, clamp(how.y / 9.0, 0.0, 1.0), own, gloss, through);
    // The tufts stand in each other's sun, the more so the deeper down.
    float open = mix(aTint.z, 0.66, 0.55 * alike), clump = textureLod(uBlock, vec3(place.xy / 2.1, 0.35), 0.0).g;
    float sun = smoothstep(-0.16, 0.74, open + 0.8 * (clump - 0.42));
    sun *= sunny(place.xy) * cloudless(place.xy, uSecs);
    if (far < 7.0) sun *= past_flies(at);
    vec3 c = lit(base, n, dir, sun, open, through, gloss, base.g > base.r * 1.12 && base.g > base.b * 1.6);
    vColor = shown(through_air(c, dir, far, max(at.z, 0.0)));
    gl_Position = uSee * vec4(at, 1.0);
}
