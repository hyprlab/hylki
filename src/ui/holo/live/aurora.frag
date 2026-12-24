vec3 heaven(vec3 dir, vec2 blur) {
    // Where this way lies on the small picture of the lights.
    float ahead = dot(dir, uAhead);
    vec2 to = vec2(dot(dir, uRight) / dot(uRight, uRight), dot(dir, uUp) / dot(uUp, uUp)) / max(ahead, 0.05);
    vec2 at = to * 0.5 + 0.5;
    vec3 lights = vec3(0.0);
    for (int i = -1; i <= 1; i++) {
        vec3 c = texture(uSoft, at + blur * float(i)).rgb;
        lights += c * c * 2.0 / 3.0;
    }
    vec3 sky = mix(vec3(0.030, 0.062, 0.105), vec3(0.0055, 0.011, 0.034), pow(clamp(dir.z * 1.9, 0.0, 1.0), 0.55));
    // Stars, fewer where the lights are.
    vec2 q = vec2(atan(dir.x, dir.y), asin(clamp(dir.z, -1.0, 1.0)));
    for (int i = 0; i < 2; i++) {
        float size = 62.0 + 70.0 * float(i);
        vec2 cell = floor(q * size), h = hash2(cell + 7.0 * float(i));
        float r = length(fract(q * size) - 0.15 - 0.7 * h) / size;
        float bright = pow(hash(cell + 21.0), 16.0) * step(0.45, h.x);
        float twinkle = 0.72 + 0.28 * sin(uSecs * (1.3 + 2.0 * h.y) + 40.0 * h.x);
        sky += mix(vec3(0.7, 0.82, 1.0), vec3(1.0, 0.86, 0.70), h.y) * bright * twinkle * 2.2 * exp(-pow(r * uSize.y / 0.80, 2.0) * 1.2) * smoothstep(0.02, 0.16, dir.z);
    }
    return sky / (1.0 + 2.0 * lights.g) + lights;
}

void main() {
    vec2 at = on_plate();
    vec3 dir = normalize(vDir);
    vec4 still = texture(uPlateA, at), one = texture(uPlateB, at), two = texture(uPlateC, at);
    // The land is as bright as the sky over it.
    vec3 left = textureLod(uSoft, vec2(0.25, 0.72), 6.0).rgb, right = textureLod(uSoft, vec2(0.75, 0.72), 6.0).rgb;
    float a = 0.55 + 0.9 * block(vec3(uSecs * 0.008, 0.2, 0.6)).b, b = 0.55 + 0.9 * block(vec3(uSecs * 0.009, 0.7, 0.1)).b;
    vec3 light = still.rgb + one.rgb * a + two.rgb * b;
    float open = one.a, water = two.a;
    vec3 seen = dir;
    vec2 blur = vec2(0.0);
    if (water > 0.01) {
        float far = min(uEye.z / max(-dir.z, 1e-3), 900.0);
        vec2 p = uEye.xy + dir.xy * far;
        vec2 q = p * vec2(0.55, 0.22);
        vec2 heave = vec2(block(vec3(q * 0.35, 0.019 * uSecs)).g, block(vec3(q * 0.35 + 0.3, 0.023 * uSecs + 0.5)).g) - 0.45;
        seen = reflect(dir, normalize(vec3(heave * vec2(0.020, 0.052) / (1.0 + 0.006 * far), 1.0)));
        seen.z = abs(seen.z);
        blur = vec2(0.0, 0.012);
    }
    // Mist lies far off over the water.
    float gone = exp(-max(still.a - 60.0, 0.0) / 5200.0);
    light = mix(vec3(0.020, 0.050, 0.070) * (0.6 + 0.6 * a), light, open > 0.5 ? 1.0 : gone);
    // And thicker low down, all along the other shore.
    float high = max((uEye.z + dir.z * still.a) * (water > 0.5 ? -1.0 : 1.0), 0.0);
    float low = (1.0 - exp(-max(still.a - 90.0, 0.0) / 330.0)) * exp(-high / 34.0) * (1.0 - open);
    light = mix(light, vec3(0.011, 0.034, 0.046) * (0.6 + 0.6 * a), 0.90 * low);
    light += heaven(seen, blur) * open;
    light *= mix(1.0, 0.66, water);
    // Smoke from the cabin's chimney.
    vec3 from = vec3(-13.4, 27.7, 6.2);
    float t = from.y / dir.y;
    vec3 p = dir * t + uEye - from;
    if (p.z > 0.0 && p.z < 8.0 && t < still.a) {
        float high = p.z / 8.0;
        float sway_ = 1.9 * high * high * 2.0 + 0.55 * (block(vec3(p.z * 0.06 - 0.035 * uSecs, 0.2, 0.01 * uSecs)).b - 0.5) * (1.0 + 4.0 * high);
        float d = abs(p.x - sway_) / (0.13 + 0.85 * high);
        float smoke = exp(-d * d * 1.6) * (1.0 - high) * smoothstep(0.0, 0.03, high) * (0.35 + 0.9 * block(vec3(p.x * 0.18, p.z * 0.13 - 0.07 * uSecs, 0.4)).g);
        light = mix(light, vec3(0.085, 0.135, 0.155) * (0.7 + 0.5 * a), smoke * 0.55);
    }
    oColor = vec4(shown(light), 1.0);
}
