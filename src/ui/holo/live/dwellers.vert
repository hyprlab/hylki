
// How those move that have no fins to speak of: the squid, the octopus, the
// eels, the sea horses and the crabs.

// Where it is in its stroke, how strong that is, and how much it hangs in the
// water rather than shoots through it: squids.rs has put all three in one.
void squid(float all, inout vec3 p, inout vec3 n) {
    float part = aTint.x, t = aTint.y, f = fract(all), k = floor(all), strong = mod(k, 64.0) / 60.0, hangs = floor(k / 64.0) / 60.0, own = TAU * gOwn;
    // It presses the water out at once, and draws it in slowly. In between
    // it only breathes.
    float shut = strong * smoothstep(0.0, 0.10, f) * smoothstep(0.62, 0.12, f), fills = strong * smoothstep(0.30, 0.65, f) * smoothstep(1.0, 0.75, f);
    float full = 0.045 * hangs * (smoothstep(0.0, 0.7, fract(0.62 * gSecs + own * 1.114)) - 0.5) * (1.0 - smoothstep(0.94, 1.0, fract(0.62 * gSecs + own * 1.114))) + 0.07 * fills - 0.22 * shut;
    float behind = max(0.02 - p.x, 0.0);
    if (part == BODY) p.yz *= 1.0 + full * smoothstep(0.05, 0.45, t);
    else if (part == FIN) {
        // A wave runs along each fin: that alone holds it where it is. For a
        // stroke they are laid close.
        float out_ = aTint.z, a = (10.0 + 4.0 * hangs) * p.x + 4.6 * gSecs + own + 0.7 * sign(p.y), folds = clamp(1.3 * shut, 0.0, 1.0);
        float wide = (0.026 + 0.030 * hangs) * (1.0 - 0.75 * folds);
        p.y *= 1.0 + full * 0.8 - 0.30 * out_ * folds;
        p.z += out_ * (wide * sin(a) - 0.045 * folds);
        n = normalize(vec3(-12.0 * wide * out_ * cos(a), -0.3 * sin(a) * sign(p.y), 1.0));
    } else if (part == LIMB) {
        float mine = aTint.z, loose = t * t;
        // Held together as it shoots along; hanging, they part and droop.
        p.yz *= 1.0 + t * (0.75 * hangs - 0.30 * shut);
        p.z -= loose * (0.050 * hangs);
        p.y += loose * (0.012 + 0.040 * hangs) * sin(0.9 * gSecs + mine * 1.7 + own - 2.6 * t);
        p.z += loose * (0.010 + 0.038 * hangs) * sin(0.8 * gSecs + mine * 2.9 + own - 2.6 * t);
        n.yz += 0.4 * loose * hangs * p.yz;
    }
    // Its head and its arms come round after the mantle, and nod with it.
    float bends = 1.15 * gBend * behind * behind * 2.4;
    p.y += bends + hangs * (0.10 * behind * behind * sin(0.53 * gSecs + 1.7 * own) + 0.012 * sin(0.8 * gSecs + own - 5.0 * p.x));
    p.z += behind * behind * (0.35 * sin(0.7 * gSecs + own) * hangs - 0.30 * shut);
    n.x += 5.5 * gBend * behind * n.y;
    n = normalize(n);
}

vec4 four(int column, int line) {
#ifdef MADE
    if (gWas) return texelFetch(uPlacesWas, ivec2(column, line), 0);
#endif
    return texelFetch(uPlaces, ivec2(column, line), 0);
}

// The middle of something long so far down it, which way it runs there, and
// its other side: of an arm where its suckers are, of an eel its back.
vec3 chain(int first, int nodes, float s, out vec3 ahead, out vec3 under) {
    float u = clamp(s, 0.0, 1.0) * float(nodes - 1);
    int i = min(int(u), nodes - 2);
    float t = u - float(i);
    vec3 b = four(first + i, 0).xyz, c = four(first + i + 1, 0).xyz;
    vec3 a = i > 0 ? four(first + i - 1, 0).xyz : 2.0 * b - c, d = i < nodes - 2 ? four(first + i + 2, 0).xyz : 2.0 * c - b;
    vec3 k1 = 0.5 * (c - a), k2 = a - 2.5 * b + 2.0 * c - 0.5 * d, k3 = 0.5 * (d - a) + 1.5 * (b - c);
    ahead = normalize(k1 + t * (2.0 * k2 + 3.0 * t * k3) + 1e-6);
    under = mix(four(first + i, 1).xyz, four(first + i + 1, 1).xyz, t);
    under = normalize(under - ahead * dot(under, ahead) + 1e-5);
    return b + t * (k1 + t * (k2 + t * k3));
}

// Its body from the root of its arms, 0, to the end of the mantle, 1.
vec3 trunk(vec3 at, vec4 root, vec3 mantle, vec4 side, float size, float u, float a, out vec3 along_) {
    // Full it is round, and empty it is long.
    vec3 p0 = at - 0.03 * size * root.xyz, p1 = at + 0.165 * size * root.xyz, p2 = p1 + (0.43 - 0.22 * root.w) * size * mantle;
    along_ = normalize((1.0 - u) * (p1 - p0) + u * (p2 - p1));
    vec3 across = normalize(side.xyz - along_ * dot(side.xyz, along_)), front = cross(across, along_);
    float r = mix(0.104, 0.112, smoothstep(0.0, 0.20, u));
    r = mix(r, 0.084, smoothstep(0.24, 0.42, u));
    r = mix(r, 0.150 * (1.0 + root.w), smoothstep(0.42, 0.70, u));
    r *= sqrt(max(1.0 - pow(max(u - 0.70, 0.0) / 0.30, 2.0), 0.0));
    // The eyes stand up out of the head.
    float off = abs(abs(a > PI_ ? a - TAU : a) - 0.92);
    r *= 1.0 + 0.36 * exp(-pow((u - 0.27) / 0.075, 2.0) - off * off * 7.0);
    // A bag without a bone in it: it is never quite even, and sags.
    float bag = smoothstep(0.38, 0.72, u), soft = 1.0 - 0.7 * side.w;
    r *= 1.0 + bag * soft * (0.035 * sin(2.0 * a + 7.0 * u - 0.9 * gSecs + 4.0 * size) + 0.030 * sin(3.0 * a - 5.0 * u + 0.61 * gSecs));
    vec3 p = (1.0 - u) * (1.0 - u) * p0 + 2.0 * u * (1.0 - u) * p1 + u * u * p2;
    p = p + size * r * (front * cos(a) * 0.94 + across * sin(a));
    p.z -= soft * bag * size * (0.030 + 0.25 * max(dot(p - at, vec3(0.0, 0.0, 1.0)) / size - 0.16, 0.0));
    return p;
}

vec3 octopus(vec4 place, vec4 how, out vec3 n) {
    float part = aTint.x, t = aTint.z, round_ = aTint.w * TAU, size = how.x;
    int first = textureSize(uPlaces, 0).x - (int(how.w + 0.5) + 1) * (8 * NODES + 2);
    vec4 root = four(first + 8 * NODES, 0), mantle = four(first + 8 * NODES, 1), side = four(first + 8 * NODES + 1, 0);
    gOwn = floor(how.w + 0.5) + clamp(mantle.w, 0.0, 0.98);
    vec3 ahead, under;
    if (part == ARM) {
        vec3 p = chain(first + int(aTint.y + 0.5) * NODES, NODES, t, ahead, under), other = cross(ahead, under);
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
            vec3 a = chain(first + arm * NODES, NODES, s, ahead, under), b = chain(first + next * NODES, NODES, s, ahead, under);
            spots[i] = mix(a, b, w) + root.xyz * size * (0.022 * (1.0 - t) + 0.030 * 4.0 * w * (1.0 - w));
        }
        n = normalize(cross(spots[1] - spots[0], spots[2] - spots[0]) + 1e-9);
        if (dot(n, root.xyz) < 0.0) n = -n;
        return spots[0];
    }
    if (part == EYE) {
        vec3 along_, unused;
        float a = 0.92 * aTint.y;
        vec3 on = trunk(place.xyz, root, mantle.xyz, side, size, 0.27, a < 0.0 ? a + TAU : a, along_);
        vec3 across = normalize(side.xyz - along_ * dot(side.xyz, along_)), front = cross(across, along_);
        vec3 axis = front * cos(a) + across * sin(a), one = along_, two = cross(axis, one);
        float deep = t * 1.9;
        n = axis * cos(deep) + (one * cos(round_) + two * sin(round_)) * sin(deep);
        vOn = axis;
        return on - 0.017 * size * axis + 0.034 * size * n;
    }
    if (part == SIPHON) {
        vec3 along_;
        vec3 on = trunk(place.xyz, root, mantle.xyz, side, size, 0.44, 2.15, along_);
        vec3 out_ = normalize(on - place.xyz - along_ * dot(on - place.xyz, along_));
        vec3 way = normalize(out_ - 0.9 * along_), one = normalize(cross(way, along_)), two = cross(way, one);
        n = one * cos(round_) + two * sin(round_);
        return on + size * (way * (0.105 * t - 0.02) + n * (0.028 - 0.010 * t) * (1.0 + 0.6 * root.w));
    }
    vec3 along_, unused;
    vec3 p = trunk(place.xyz, root, mantle.xyz, side, size, t, round_, along_);
    float to = t < 0.97 ? 0.012 : -0.012;
    vec3 down = trunk(place.xyz, root, mantle.xyz, side, size, t + to, round_, unused) - p;
    vec3 about = trunk(place.xyz, root, mantle.xyz, side, size, min(t, 0.985), mod(round_ + 0.05, TAU), unused) - trunk(place.xyz, root, mantle.xyz, side, size, min(t, 0.985), round_, unused);
    n = normalize(cross(about, down) * sign(to) + 1e-9);
    if (t > 0.985) n = along_;
    return p;
}

// It stands on its rolled-up tail, and what is higher gives way more.
void seahorse(float beat, float steep, inout vec3 p, inout vec3 n) {
    float high = max(p.z, 0.0), bends = 0.055 * sin(0.71 * gSecs + beat) + 0.020 * sin(1.63 * gSecs + 2.0 * beat);
    if (aTint.x == FIN) {
        // They whir: a wave runs down the back fin many times a second.
        float out_ = aTint.w, side = aTint.z, a = side == 0.0 ? 9.0 * aTint.y - 26.0 * gSecs : 5.0 * aTint.y - 21.0 * gSecs + side;
        float wide = side == 0.0 ? 0.016 : 0.010;
        p.y += out_ * wide * sin(a);
        n = normalize(n + vec3(0.0, 0.0, 0.8 * out_ * cos(a)));
    }
    // It nods, and holds its head level as it leans.
    float neck = smoothstep(0.68, 0.84, p.z), nod = neck * (0.10 * sin(0.47 * gSecs + 1.7 * beat) + 0.05 * sin(1.21 * gSecs + beat) - 0.6 * steep);
    vec2 q = vec2(p.x + 0.12, p.z - 0.78);
    float c = cos(nod), s = sin(nod);
    q = vec2(c * q.x - s * q.y, s * q.x + c * q.y);
    p.x = q.x - 0.12;
    p.z = q.y + 0.78;
    n.xz = vec2(c * n.x - s * n.z, s * n.x + c * n.z);
    p.y += bends * high * high;
    n.z -= 2.0 * bends * high * n.y;
    n = normalize(n);
}

vec3 moray(vec4 how, out vec3 n) {
    float part = aTint.x, t = aTint.y, before = aTint.z, beat = how.y;
    vec3 p = aPos3, ahead, up;
    n = aNormal;
    // Its mouth opens and shuts: that is how it breathes.
    float gape = 0.20 + 0.16 * sin(1.7 * gSecs + beat) + 0.45 * smoothstep(0.86, 1.0, sin(0.23 * gSecs + beat));
    p.z += part == LIMB ? -before * gape : before * 0.35 * gape;
    if (part == FIN) p.y += aTint.w * (0.007 * sin(30.0 * t - 5.0 * gSecs) + 0.004 * sin(47.0 * t - 6.3 * gSecs));
    int first = textureSize(uPlaces, 0).x - SOFT - (int(how.z + 0.5) + 1) * LONG;
    vec3 at = chain(first, LONG, 0.5 - p.x, ahead, up), side = cross(ahead, up);
    n = -ahead * n.x + side * n.y + up * n.z;
    return at + how.x * (side * p.y + up * p.z);
}

vec2 round_by(vec2 v, float a) {
    float s = sin(a), c = cos(a);
    return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}

void crab(float which, inout vec3 p, inout vec3 n) {
    float part = aTint.x, t = aTint.y, side = aTint.w;
    int first = textureSize(uPlaces, 0).x - CRABS - (int(which + 0.5) + 1) * 6;
    vec4 up = four(first + 4, 0);
    if (part == LIMB) {
        // The foot is where it stands, the root is with the body, and the
        // knee goes up as the two come closer together.
        vec3 off = four(first + int(aTint.z + 0.5), side > 0.0 ? 0 : 1).xyz;
        float knee = smoothstep(0.0, 0.33, t) * smoothstep(1.0, 0.45, t);
        p += off * t;
        p.z += knee * clamp(-0.55 * side * off.y - 0.25 * abs(off.x), -0.05, 0.09);
    } else if (part == CLAW) {
        vec3 how = four(first + 5, side > 0.0 ? 0 : 1).xyz, joint = vec3(0.095, side * 0.140, -0.012), wrist = vec3(0.265, side * 0.235, 0.018);
        float hand = aTint.z > 0.5 ? 1.0 : smoothstep(0.80, 1.0, t);
        // Its fingers open.
        if (aTint.z > 0.5) p.xy += (aTint.z - 2.0) * vec2(0.76 * side, 0.65) * 0.040 * t * how.z;
        // The hand bends in at the wrist, and the arm turns where it begins.
        vec3 q = p - wrist, m = n;
        float in_ = -side * 0.75 * how.y * hand, up_ = -0.55 * how.x * hand * (how.x < 0.0 ? 1.0 : -0.4);
        q.xy = round_by(q.xy, in_);
        m.xy = round_by(m.xy, in_);
        q.xz = round_by(q.xz, -up_);
        m.xz = round_by(m.xz, -up_);
        q += wrist - joint;
        in_ = -side * 0.55 * how.y;
        q.xy = round_by(q.xy, in_);
        m.xy = round_by(m.xy, in_);
        q.xz = round_by(q.xz, 0.95 * how.x);
        m.xz = round_by(m.xz, 0.95 * how.x);
        p = q + joint;
        n = m;
    } else if (part == EYE || p.z > 0.05 && p.x > 0.12) {
        // They stand on stalks, which it can lay down before it.
        float down = four(first + 4, 1).w, high = max(p.z - 0.015, 0.0);
        vec2 q = round_by(vec2(p.x - 0.128, high), -1.1 * down);
        p.x = 0.128 + q.x;
        p.z = min(p.z, 0.015) + q.y;
        p.y += 0.16 * high * up.w;
    }
    // How it lies on the sand.
    vec3 aside = normalize(vec3(0.0, up.z, -up.y)), ahead = cross(aside, up.xyz);
    p = ahead * p.x + aside * p.y + up.xyz * p.z;
    n = ahead * n.x + aside * n.y + up.xyz * n.z;
}
