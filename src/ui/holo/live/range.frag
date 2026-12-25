// The mountains and the hills before them, with miles of air between.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how hollow it lies, how it was worn, 1 for the hills
out vec4 oColor;

// The light is let come more from the side than the sun stands: against it
// they would be flat.
const vec3 SIDE = vec3(0.760, -0.290, 0.582);

// How tall they stand against how they were raised; mountains.rs has it too.
const float TALL = 0.62;

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far, n = normalize(vFaces), base;
    vec4 wide = texture(uBlock, vAt / 830.0), mid = texture(uBlock, vAt / 270.0), fine = texture(uBlock, vAt / 91.0);
    float shut = 1.0, z = (vAt.z + 45.0) / TALL;
    if (vTint.z > 0.5) {
        // Open grass, in patches of two greens.
        base = mix(vec3(0.075, 0.160, 0.024), vec3(0.170, 0.205, 0.052), clamp(0.6 * wide.b + 0.5 * mid.a, 0.0, 1.0)) * (0.80 + 0.45 * fine.g);
        n = normalize(n + 0.30 * vec3(mid.ga - 0.48, 0.0));
    } else {
        // Gullies too fine for the mesh.
        // They run down the faces.
        vec4 runs = texture(uBlock, vec3(vAt.xy / 74.0, z / 420.0)), thin = texture(uBlock, vec3(vAt.xy / 31.0, z / 190.0));
        vec3 rough_ = vec3(0.62 * (runs.ga - 0.47) + 0.42 * (thin.ga - 0.47) + 0.40 * (mid.ga - 0.47), 0.0);
        n = normalize(n + rough_);
        // As steep as it was when it was worn.
        vec3 steep = normalize(vec3(vFaces.xy, vFaces.z * TALL));
        float hollow = vTint.x;
        float layers = 0.5 + 0.5 * sin(z / 17.0 + 9.0 * wide.b + 2.0 * mid.g);
        vec3 rock = mix(vec3(0.050, 0.047, 0.050), vec3(0.235, 0.210, 0.188), clamp(0.35 * thin.g + 0.25 * runs.g + 0.28 * layers + 0.35 * (vTint.y - 0.5), 0.0, 1.0));
        vec3 alp = mix(vec3(0.075, 0.110, 0.030), vec3(0.150, 0.150, 0.060), wide.a);
        float ragged = 210.0 * (wide.g - 0.45) + 150.0 * (mid.g - 0.45);
        base = mix(rock, alp, smoothstep(0.55, 0.74, normalize(steep + rough_).z + 0.35 * (0.5 - vTint.y)) * (1.0 - smoothstep(430.0, 700.0, z + ragged)));
        // Snow lies where it is not too steep, and longest in the hollows.
        float snow = smoothstep(700.0, 960.0, z + 0.7 * ragged + 620.0 * (hollow - 0.5)) * smoothstep(0.47, 0.57, steep.z + 0.55 * (hollow - 0.5) + 0.20 * (runs.g - 0.47) + 0.10 * (thin.g - 0.47) + 0.00018 * (z - 900.0));
        base = mix(base, vec3(0.86, 0.90, 0.97), snow);
        shut = mix(1.12, 0.42, smoothstep(0.2, 0.95, hollow));
    }
    float open = cloudless(vAt.xy * 0.22);
    vec3 light = base * shut * (SUNLIGHT * 0.98 * open * max(dot(n, SIDE), 0.0) + SKYLIGHT * (0.30 + 0.32 * n.z));
    vec3 haze = sky(normalize(vec3(dir.xy, 0.05))) * vec3(0.72, 0.84, 0.98);
    // The air is thicker over the plain than round the peaks.
    float thick = exp(-z / 900.0);
    light = mix(haze, light, exp(-far * mix(0.42, 1.0, thick) / 8800.0));
    oColor = vec4(shown(light), 1.0);
}
