// The floor's grid runs toward you, the sun hangs in stripes, and a ring of
// light breathes.
vec3 land(vec2 p) {
    // The hills to both sides, on the corners of the grid.
    float off = abs(p.x) - 13.0;
    float high = smoothstep(0.0, 26.0, off) * (1.0 - 0.5 * smoothstep(60.0, 120.0, p.y));
    return vec3(high * (2.0 + 15.0 * hash(floor(p / 5.0) + 3.0)), 0.0, 0.0);
}

float facet(vec2 p) {
    vec2 c = floor(p / 5.0) * 5.0, f = fract(p / 5.0);
    float a = land(c).x, b = land(c + vec2(5.0, 0.0)).x, d = land(c + vec2(0.0, 5.0)).x, e = land(c + 5.0).x;
    return f.x + f.y < 1.0 ? a + (b - a) * f.x + (d - a) * f.y : e + (d - e) * (1.0 - f.x) + (b - e) * (1.0 - f.y);
}

float lines(vec2 at, vec2 pixel, float wide) {
    vec2 d = abs(fract(at + 0.5) - 0.5);
    vec2 l = smoothstep(wide + pixel, vec2(wide) * 0.4, d) * clamp(wide / pixel * 2.0, 0.0, 1.0);
    return max(l.x, l.y);
}

vec3 heaven(vec3 dir) {
    float up = max(dir.z, 0.0);
    vec3 c = mix(vec3(1.0, 0.24, 0.48), vec3(0.36, 0.07, 0.52), smoothstep(0.0, 0.22, up));
    c = mix(c, vec3(0.055, 0.020, 0.19), smoothstep(0.12, 0.52, up));
    // Stars.
    vec2 q = vec2(atan(dir.x, dir.y), asin(clamp(dir.z, -1.0, 1.0))) * 74.0;
    vec2 cell = floor(q), h = hash2(cell);
    vec2 s = abs(fract(q) - 0.2 - 0.6 * h);
    float star = exp(-(s.x + s.y) * 24.0) + 0.5 * exp(-s.x * 90.0 - s.y * 11.0) + 0.5 * exp(-s.y * 90.0 - s.x * 11.0);
    c += vec3(1.0, 0.85, 1.0) * star * step(0.90, hash(cell + 9.0)) * (0.55 + 0.45 * sin(uSecs * 1.4 + 50.0 * h.x)) * smoothstep(0.12, 0.4, up) * 1.6;
    // The sun: cut into stripes that sink through it.
    float r = acos(clamp(dot(dir, SUN), -1.0, 1.0));
    float down = (dir.z - SUN.z) / DISC;
    float cut = fract(down * 5.2 + 0.075 * uSecs), thick = clamp(0.06 - 0.52 * down, 0.0, 0.62);
    float edge = fwidth(down * 5.2) + 1e-4;
    float stripe = down > 0.10 ? 1.0 : smoothstep(thick - edge, thick + edge, cut);
    float in_ = smoothstep(DISC + 0.0012, DISC - 0.0012, r) * stripe;
    vec3 sun = mix(vec3(1.0, 0.10, 0.52), vec3(1.0, 0.82, 0.22), smoothstep(-0.75, 0.95, down));
    c += vec3(1.0, 0.22, 0.45) * (0.30 * exp(-max(r - DISC, 0.0) * 9.0));
    c = mix(c, sun * 1.75, in_);
    // Bars of cloud, lit from below.
    float bank = block(vec3(dir.x / (up + 0.25) * 0.16 + 0.0016 * uSecs, up * 1.25, 0.3)).b * 0.7 + block(vec3(dir.x / (up + 0.25) * 0.5 + 0.0024 * uSecs, up * 4.2, 0.6)).b * 0.3;
    float cloud = smoothstep(0.53, 0.72, bank) * smoothstep(0.03, 0.12, up) * smoothstep(0.50, 0.25, up);
    c = mix(c, mix(vec3(0.50, 0.12, 0.50), vec3(1.15, 0.45, 0.62), smoothstep(0.75, 0.55, bank)), cloud * 0.62);
    return c;
}

// The hills along a ray, as a net of light.
vec4 hills(vec3 from, vec3 dir) {
    float t = 14.0;
    for (int i = 0; i < 64; i++) {
        vec3 p = from + dir * t;
        float d = p.z - facet(p.xy);
        if (d < 0.02 * t * 0.05) break;
        t += clamp(d * 0.42, 0.12, 5.0);
        if (t > 125.0) return vec4(0.0);
    }
    vec3 p = from + dir * t;
    if (p.z < 0.03) return vec4(0.0);
    vec2 at = p.xy / 5.0, f = fract(at);
    float pixel = t * 2.0 * length(uUp) / uSize.y / 5.0;
    float net = lines(at, vec2(pixel * 1.6), 0.012);
    float slant = abs(f.x + f.y - 1.0) * 0.7;
    net = max(net, smoothstep(0.012 + pixel * 1.6, 0.004, slant) * clamp(0.024 / pixel, 0.0, 1.0));
    float shade = hash(floor(at) + step(1.0, f.x + f.y) * 0.5);
    vec3 c = mix(vec3(0.050, 0.012, 0.11), vec3(0.16, 0.030, 0.24), shade) + 0.18 * vec3(1.0, 0.2, 0.5) * smoothstep(6.0, 0.0, p.z) * 0.4;
    c += mix(vec3(0.10, 0.75, 1.10), vec3(1.1, 0.16, 0.85), smoothstep(1.0, 13.0, p.z)) * net * 1.25;
    return vec4(mix(c, vec3(0.62, 0.13, 0.48), 1.0 - exp(-t / 95.0)), 1.0);
}

vec3 seen(vec3 from, vec3 dir) {
    vec3 c = heaven(dir);
    vec4 h = hills(from, dir);
    return mix(c, h.rgb, h.a);
}

vec3 grid(vec2 p, float t, vec3 dir) {
    // Pulses run along the lines now and then.
    float run = 0.55 * uSecs;
    vec2 at = vec2(p.x, p.y + run) / 1.25;
    float pixel = t * 2.0 * length(uUp) / uSize.y / 1.25;
    vec2 pixels = vec2(pixel, pixel / max(-dir.z, 0.02)) * 1.1;
    float net = lines(at, pixels, 0.011), glow = 0.0;
    vec2 d = abs(fract(at + 0.5) - 0.5);
    glow = exp(-d.x * 11.0) + exp(-d.y * 11.0);
    float fade = exp(-t / 34.0);
    vec3 hue = mix(vec3(0.16, 0.85, 1.25), vec3(1.35, 0.16, 0.95), smoothstep(2.0, 26.0, t));
    float lane = floor(at.x + 0.5), beat = fract(uSecs * 0.11 + hash(vec2(lane, 2.0)));
    float pulse = exp(-abs(p.y - 60.0 * beat) * 0.55) * step(0.62, hash(vec2(lane, floor(uSecs * 0.11 + hash(vec2(lane, 2.0))))));
    return hue * (net * 1.7 + 0.085 * glow) * fade + vec3(0.8, 1.2, 1.4) * pulse * smoothstep(0.05, 0.0, d.x) * 2.0 * fade;
}

void main() {
    vec2 at = on_plate();
    vec3 dir = normalize(vDir);
    vec4 still = texture(uPlateA, at), sun = texture(uPlateB, at), ring = texture(uPlateC, at);
    float breath = 0.82 + 0.18 * sin(uSecs * 0.55) + 0.05 * sin(uSecs * 2.3);
    vec3 light = still.rgb + sun.rgb * 0.95 + ring.rgb * breath;
    float open = sun.a, floor_ = smoothstep(0.75, 1.0, ring.a), ball = smoothstep(0.25, 0.5, ring.a) - floor_;
    vec3 from = uEye, way = dir;
    float t = uEye.z / max(-dir.z, 1e-4);
    vec2 p = uEye.xy + dir.xy * t;
    if (floor_ > 0.01) {
        way = vec3(dir.xy, abs(dir.z));
        from = vec3(p, 0.0);
    } else if (ball > 0.02) {
        // The balls mirror all that moves as well.
        for (int i = 0; i < 2; i++) {
            vec3 mid = i == 0 ? vec3(3.35, 7.4, 0.62) : vec3(-3.55, 8.6, 2.95);
            float r = i == 0 ? 0.62 : 0.40;
            vec3 o = uEye - mid;
            float b = dot(o, dir), c = b * b - dot(o, o) + r * r;
            if (c > 0.0) {
                from = uEye + dir * (-b - sqrt(c));
                way = reflect(dir, normalize(from - mid));
            }
        }
        if (way.z < 0.0) {
            float down = from.z / -way.z;
            vec2 q = from.xy + way.xy * down;
            light += grid(q, down + 4.0, way) * open + seen(vec3(q, 0.0), vec3(way.xy, -way.z)) * 0.35 * open;
            open = 0.0;
        }
    }
    if (open > 0.002) light += seen(from, way) * open;
    // Violet haze over the far floor.
    float graze = pow(1.0 - clamp(-dir.z, 0.0, 1.0), 6.0);
    light = mix(light, light * (0.20 + 0.60 * graze) + vec3(0.022, 0.006, 0.045), floor_);
    if (floor_ > 0.01) light += grid(p, t, dir) * floor_;
    // The ring itself, and its light in the air.
    float d = (RING.y - uEye.y) / dir.y;
    vec3 q = uEye + dir * d - RING;
    float off = abs(length(q.xz) - ROUND);
    float front = step(d - 0.3, still.a) * (1.0 - floor_);
    light += (vec3(0.55, 1.5, 1.6) * smoothstep(0.075, 0.03, off) * 2.6 * front + vec3(0.05, 0.62, 0.80) * (exp(-off * 5.0) * 0.55 + exp(-off * 1.5) * 0.10)) * breath;
    if (floor_ > 0.01) {
        vec3 w = vec3(dir.xy, -dir.z);
        vec3 m = vec3(p, 0.0) + w * ((RING.y - p.y) / w.y) - RING;
        float o = abs(length(m.xz) - ROUND);
        light += vec3(0.10, 0.85, 1.05) * (smoothstep(0.10, 0.02, o) * 1.0 + 0.30 * exp(-o * 5.0)) * floor_ * breath * step(p.y, RING.y) * open;
    }
    oColor = vec4(shown(light), 1.0);
}
