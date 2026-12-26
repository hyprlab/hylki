
// How those move that have no fins to speak of: the squid, the octopus, the
// eels and the crabs.

void squid(float beat, inout vec3 p, inout vec3 n) {
    float part = aTint.x, t = aTint.y, stroke = 0.42 * gSecs + beat, f = fract(stroke);
    // It draws water in slowly and presses it out at once.
    float full = 0.05 * smoothstep(0.25, 0.9, f) - 0.17 * smoothstep(0.0, 0.10, f) * smoothstep(0.55, 0.12, f);
    if (part == BODY) p.yz *= 1.0 + full * smoothstep(0.10, 0.45, t);
    else if (part == FIN) {
        // A wave runs down each fin, and it folds in for a stroke.
        float out_ = aTint.z, a = 13.0 * p.x + 5.2 * gSecs + beat + 0.5 * sign(p.y), folds = smoothstep(0.0, 0.06, f) * smoothstep(0.40, 0.15, f);
        p.y *= 1.0 + full * 0.8 - 0.22 * out_ * folds;
        p.z += out_ * (0.040 * sin(a) * (1.0 - 0.6 * folds) - 0.035 * folds);
        n = normalize(vec3(-0.52 * out_ * cos(a), -0.3 * sin(a) * sign(p.y), 1.0));
    } else if (part == LIMB) {
        float own = aTint.z, loose = t * t;
        p.yz *= 1.0 + 0.55 * t * smoothstep(0.35, 0.8, f) * smoothstep(1.0, 0.85, f);
        p.y += loose * (0.022 * sin(1.3 * gSecs + own * 1.7 - 2.5 * t) + 0.060 * sin(0.5 * gSecs + beat - 1.5 * t));
        p.z += loose * (0.020 * sin(1.1 * gSecs + own * 2.9 - 2.5 * t) + 0.030 * sin(0.43 * gSecs + 1.7 * beat - 1.5 * t));
    }
    p.x += 0.055 * (smoothstep(0.02, 0.45, f) - f);
    p.z += 0.020 * sin(0.8 * gSecs + 2.0 * beat);
}

vec4 four(int column, int line) {
#ifdef MADE
    if (gWas) return texelFetch(uPlacesWas, ivec2(column, line), 0);
#endif
    return texelFetch(uPlaces, ivec2(column, line), 0);
}

// The middle of an arm so far down it, which way it runs there and where its
// suckers are.
vec3 chain(int first, float s, out vec3 ahead, out vec3 under) {
    float u = clamp(s, 0.0, 1.0) * float(NODES - 1);
    int i = min(int(u), NODES - 2);
    float t = u - float(i);
    vec3 b = four(first + i, 0).xyz, c = four(first + i + 1, 0).xyz;
    vec3 a = i > 0 ? four(first + i - 1, 0).xyz : 2.0 * b - c, d = i < NODES - 2 ? four(first + i + 2, 0).xyz : 2.0 * c - b;
    vec3 k1 = 0.5 * (c - a), k2 = a - 2.5 * b + 2.0 * c - 0.5 * d, k3 = 0.5 * (d - a) + 1.5 * (b - c);
    ahead = normalize(k1 + t * (2.0 * k2 + 3.0 * t * k3) + 1e-6);
    under = mix(four(first + i, 1).xyz, four(first + i + 1, 1).xyz, t);
    under = normalize(under - ahead * dot(under, ahead) + 1e-5);
    return b + t * (k1 + t * (k2 + t * k3));
}

// Its body from the root of its arms, 0, to the end of the mantle, 1.
vec3 trunk(vec3 at, vec4 root, vec3 mantle, vec3 side, float size, float u, float a, out vec3 along_) {
    vec3 p0 = at - 0.03 * size * root.xyz, p1 = at + 0.165 * size * root.xyz, p2 = p1 + 0.43 * size * mantle;
    along_ = normalize((1.0 - u) * (p1 - p0) + u * (p2 - p1));
    vec3 across = normalize(side - along_ * dot(side, along_)), front = cross(across, along_);
    float r = mix(0.104, 0.112, smoothstep(0.0, 0.20, u));
    r = mix(r, 0.084, smoothstep(0.24, 0.42, u));
    r = mix(r, 0.150 * (1.0 + root.w), smoothstep(0.42, 0.70, u));
    r *= sqrt(max(1.0 - pow(max(u - 0.70, 0.0) / 0.30, 2.0), 0.0));
    // The eyes stand up out of the head.
    float off = abs(abs(a > PI_ ? a - TAU : a) - 0.92);
    r *= 1.0 + 0.36 * exp(-pow((u - 0.27) / 0.075, 2.0) - off * off * 7.0);
    vec3 p = (1.0 - u) * (1.0 - u) * p0 + 2.0 * u * (1.0 - u) * p1 + u * u * p2;
    return p + size * r * (front * cos(a) * 0.94 + across * sin(a));
}

vec3 octopus(vec4 place, vec4 how, out vec3 n) {
    float part = aTint.x, t = aTint.z, round_ = aTint.w * TAU, size = how.x;
    int first = textureSize(uPlaces, 0).x - (int(how.w + 0.5) + 1) * (8 * NODES + 2);
    vec4 root = four(first + 8 * NODES, 0), mantle = four(first + 8 * NODES, 1), side = four(first + 8 * NODES + 1, 0);
    gOwn = floor(how.w + 0.5) + clamp(mantle.w, 0.0, 0.98);
    vec3 ahead, under;
    if (part == ARM) {
        vec3 p = chain(first + int(aTint.y + 0.5) * NODES, t, ahead, under), other = cross(ahead, under);
        float r = size * (0.056 * pow(1.0 - t, 1.05) + 0.0035), c = cos(round_), s = sin(round_);
        // Flat where the suckers are.
        vec3 out_ = -under * c * (c < 0.0 ? 0.72 : 1.0) + other * s * 1.06;
        n = normalize(-under * c * (c < 0.0 ? 1.25 : 1.0) + other * s + 0.06 * ahead);
        return p + r * out_;
    }
    if (part == WEB) {
        int arm = int(aTint.y + 0.5), next = (arm + 1) % 8;
        float v = aTint.w;
        vec3 spots[3];
        for (int i = 0; i < 3; i++) {
            float w = v + (i == 1 ? 0.04 : 0.0), s = 0.40 * (t + (i == 2 ? 0.04 : 0.0));
            // Its edge hangs in a bow from one arm to the next.
            s *= 1.0 - 0.52 * 4.0 * w * (1.0 - w);
            vec3 a = chain(first + arm * NODES, s, ahead, under), b = chain(first + next * NODES, s, ahead, under);
            spots[i] = mix(a, b, w) + root.xyz * size * (0.022 * (1.0 - t) + 0.030 * 4.0 * w * (1.0 - w));
        }
        n = normalize(cross(spots[1] - spots[0], spots[2] - spots[0]) + 1e-9);
        if (dot(n, root.xyz) < 0.0) n = -n;
        return spots[0];
    }
    if (part == EYE) {
        vec3 along_, unused;
        float a = 0.92 * aTint.y;
        vec3 on = trunk(place.xyz, root, mantle.xyz, side.xyz, size, 0.27, a < 0.0 ? a + TAU : a, along_);
        vec3 across = normalize(side.xyz - along_ * dot(side.xyz, along_)), front = cross(across, along_);
        vec3 axis = front * cos(a) + across * sin(a), one = along_, two = cross(axis, one);
        float deep = t * 1.9;
        n = axis * cos(deep) + (one * cos(round_) + two * sin(round_)) * sin(deep);
        vOn = axis;
        return on - 0.017 * size * axis + 0.034 * size * n;
    }
    if (part == SIPHON) {
        vec3 along_;
        vec3 on = trunk(place.xyz, root, mantle.xyz, side.xyz, size, 0.44, 2.15, along_);
        vec3 out_ = normalize(on - place.xyz - along_ * dot(on - place.xyz, along_));
        vec3 way = normalize(out_ - 0.9 * along_), one = normalize(cross(way, along_)), two = cross(way, one);
        n = one * cos(round_) + two * sin(round_);
        return on + size * (way * (0.105 * t - 0.02) + n * (0.028 - 0.010 * t) * (1.0 + 0.6 * root.w));
    }
    vec3 along_, unused;
    vec3 p = trunk(place.xyz, root, mantle.xyz, side.xyz, size, t, round_, along_);
    float to = t < 0.97 ? 0.012 : -0.012;
    vec3 down = trunk(place.xyz, root, mantle.xyz, side.xyz, size, t + to, round_, unused) - p;
    vec3 about = trunk(place.xyz, root, mantle.xyz, side.xyz, size, min(t, 0.985), mod(round_ + 0.05, TAU), unused) - trunk(place.xyz, root, mantle.xyz, side.xyz, size, min(t, 0.985), round_, unused);
    n = normalize(cross(about, down) * sign(to) + 1e-9);
    if (t > 0.985) n = along_;
    return p;
}

void eel(float beat, inout vec3 p, inout vec3 n) {
    float part = aTint.x, t = aTint.y, before = aTint.z;
    if (uKind == GARDEN) {
        // All lean into the same slow water, and each draws back at times.
        float up = smoothstep(0.92, 0.0, t);
        p.y += 0.11 * up * sin(0.75 * gSecs + 0.35 * beat - 1.8 * up);
        p.x += 0.07 * up * sin(0.52 * gSecs + 0.6 * beat - 1.5 * up);
        p.z -= 0.62 * smoothstep(0.80, 0.98, sin(0.13 * gSecs + 5.0 * beat));
        return;
    }
    // Its mouth opens and shuts: that is how it breathes.
    float gape = 0.20 + 0.16 * sin(1.7 * gSecs + beat) + 0.45 * smoothstep(0.86, 1.0, sin(0.23 * gSecs + beat));
    p.z += part == LIMB ? -before * gape : before * 0.35 * gape;
    if (uKind == MORAY) {
        float out_ = smoothstep(0.56, 0.08, t);
        p.y += out_ * (0.055 * sin(0.61 * gSecs + beat) + 0.030 * sin(1.13 * gSecs + 2.0 * beat - 1.5 * out_));
        p.z += out_ * 0.022 * sin(0.83 * gSecs + 1.3 * beat);
        // Now and then it draws back a little.
        float back = smoothstep(0.55, 1.0, sin(0.17 * gSecs + 1.7 * beat));
        p -= out_ * back * vec3(0.13, 0.0, 0.09);
        if (part == FIN) p.y += 0.006 * aTint.w * sin(30.0 * t + 3.0 * gSecs);
        return;
    }
    float a = 9.2 * p.x + 3.1 * gSecs + beat, wide = 0.012 + 0.105 * pow(t, 1.15);
    p.y += wide * sin(a);
    n.x -= 9.2 * wide * cos(a) * n.y;
    n = normalize(n);
    if (part == FIN) p.y += 0.010 * aTint.w * sin(a * 2.3 - 1.0);
}

void crab(float steps, inout vec3 p, inout vec3 n) {
    float part = aTint.x, t = aTint.y, which = aTint.z, side = aTint.w, quick = abs(gBend);
    float bob = 0.006 * quick * sin(steps * 2.0 * TAU) + 0.004 * sin(1.1 * gSecs + 9.0 * gOwn);
    if (part == LIMB) {
        // A foot stands while the body goes over it, and is put forward after.
        float f = fract(steps + 0.5 * which + (side > 0.0 ? 0.25 : 0.0) + 0.13 * which);
        float at = f < 0.62 ? 0.5 - f / 0.62 : smoothstep(0.62, 1.0, f) - 0.5, up = f < 0.62 ? 0.0 : sin((f - 0.62) / 0.38 * 3.1416);
        float far = smoothstep(0.0, 1.0, t);
        p.y += 0.13 * at * far;
        p.z += 0.075 * up * quick * far * (0.4 + 0.6 * t) + bob * (1.0 - far);
        return;
    }
    p.z += bob;
    if (part == CLAW) {
        float w = which > 0.5 ? 1.0 : t, lifts = smoothstep(0.35, 1.0, sin(0.37 * gSecs * (1.0 + 0.3 * gOwn) + 20.0 * gOwn + 0.9 * side));
        p.z += w * (0.085 * lifts + 0.010 * sin(1.3 * gSecs + side + 8.0 * gOwn));
        p.x -= w * 0.030 * lifts;
        float open = 0.35 + 0.65 * smoothstep(0.2, 0.9, sin(2.2 * gSecs + 30.0 * gOwn + 2.0 * side)) * lifts;
        if (which > 0.5) p.xy += (which - 2.0) * vec2(0.76 * side, 0.65) * 0.036 * t * open;
    } else if (part == EYE || p.z > 0.05 && p.x > 0.12) p.y += 0.004 * sin(1.7 * gSecs + 11.0 * gOwn);
}
