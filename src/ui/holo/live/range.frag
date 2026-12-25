// The mountains and the hills before them, with miles of air between.
in vec3 vAt;
in vec3 vFaces;
in vec4 vTint;           // how hollow it lies, how it was worn, 1 for the hills
out vec4 oColor;

// The light is let come more from the side than the sun stands: against it
// they would be flat.
const vec3 SIDE = vec3(0.760, -0.290, 0.582);

void main() {
    vec3 off = vAt - uEye;
    float far = length(off);
    vec3 dir = off / far, n = normalize(vFaces), base;
    vec4 wide = texture(uBlock, vAt / 830.0), mid = texture(uBlock, vAt / 270.0), fine = texture(uBlock, vAt / 91.0);
    float shut = 1.0;
    if (vTint.z > 0.5) {
        // Pastures, and woods that swallow the light.
        float woods = smoothstep(0.35, 0.65, vTint.y);
        base = mix(mix(vec3(0.090, 0.170, 0.028), vec3(0.170, 0.200, 0.055), wide.b), mix(vec3(0.016, 0.044, 0.014), vec3(0.040, 0.082, 0.020), fine.g), woods);
        n = normalize(n + 0.5 * woods * vec3(fine.ga - 0.48, 0.0));
        shut = mix(1.0, 0.72, woods);
    } else {
        // Gullies too fine for the mesh.
        // They run down the faces.
        vec4 runs = texture(uBlock, vec3(vAt.xy / 74.0, vAt.z / 420.0)), thin = texture(uBlock, vec3(vAt.xy / 31.0, vAt.z / 190.0));
        n = normalize(n + vec3(0.62 * (runs.ga - 0.47) + 0.42 * (thin.ga - 0.47) + 0.40 * (mid.ga - 0.47), 0.0));
        float hollow = vTint.x, z = vAt.z + 45.0;
        float layers = 0.5 + 0.5 * sin(z / 17.0 + 9.0 * wide.b + 2.0 * mid.g);
        vec3 rock = mix(vec3(0.050, 0.047, 0.050), vec3(0.235, 0.210, 0.188), clamp(0.35 * thin.g + 0.25 * runs.g + 0.28 * layers + 0.35 * (vTint.y - 0.5), 0.0, 1.0));
        vec3 alp = mix(vec3(0.075, 0.110, 0.030), vec3(0.150, 0.150, 0.060), wide.a);
        vec3 woods = mix(vec3(0.012, 0.034, 0.014), vec3(0.030, 0.060, 0.022), fine.g);
        float ragged = 210.0 * (wide.g - 0.45) + 150.0 * (mid.g - 0.45);
        base = mix(rock, alp, smoothstep(0.55, 0.74, n.z + 0.35 * (0.5 - vTint.y)) * (1.0 - smoothstep(430.0, 700.0, z + ragged)));
        base = mix(base, woods, smoothstep(0.42, 0.62, n.z + 0.1) * (1.0 - smoothstep(250.0, 380.0, z + ragged)));
        // Snow lies where it is not too steep, and longest in the hollows.
        float snow = smoothstep(700.0, 960.0, z + 0.7 * ragged + 620.0 * (hollow - 0.5)) * smoothstep(0.47, 0.57, normalize(vFaces).z + 0.55 * (hollow - 0.5) + 0.20 * (runs.g - 0.47) + 0.10 * (thin.g - 0.47) + 0.00018 * (z - 900.0));
        base = mix(base, vec3(0.86, 0.90, 0.97), snow);
        shut = mix(1.12, 0.42, smoothstep(0.2, 0.95, hollow));
    }
    float open = cloudless(vAt.xy * 0.22);
    vec3 light = base * shut * (SUNLIGHT * 0.98 * open * max(dot(n, SIDE), 0.0) + SKYLIGHT * (0.30 + 0.32 * n.z));
    vec3 haze = sky(normalize(vec3(dir.xy, 0.05))) * vec3(0.72, 0.84, 0.98);
    // The air is thicker over the plain than round the peaks.
    float thick = exp(-max(vAt.z, 0.0) / 900.0);
    light = mix(haze, light, exp(-far * mix(0.42, 1.0, thick) / 8800.0));
    oColor = vec4(shown(light), 1.0);
}
