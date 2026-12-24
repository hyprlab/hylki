// The paper's face. It starts as a piece of the window (uFrom) and becomes
// the page (uPage); at rest, flat and lit from the front, it is exactly the
// page's own pixels, since the live message is laid over it there.
in vec2 vAt;
in vec3 vNormal;
out vec4 oColor;

uniform vec4 uRect;
uniform sampler2D uFrom;
uniform sampler2D uPage;
uniform vec4 uFromUv;     // the piece, in the window's still
uniform vec2 uFromSize;   // and its size in pixels
uniform vec2 uPageSize;
uniform vec2 uHas;        // whether each picture is there
uniform float uMix;       // 0 the piece, 1 the page
uniform vec3 uPaper;
uniform float uRadius;
uniform float uAlpha;
uniform float uBlur;
uniform vec4 uFog;        // the room's color, and how much of it
uniform vec4 uEdge;       // the account's color round it, and how much
uniform float uLine;      // how wide that line is
uniform float uGrain;
uniform float uGlow;      // under the pointer

const vec3 LIGHT = vec3(-0.30, -0.50, 0.81);

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float outline(vec2 at, vec2 size, float r) {
    vec2 q = abs(at - 0.5 * size) - 0.5 * size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    vec2 size = uRect.zw;
    float d = outline(vAt, size, uRadius);
    float soft = max(fwidth(d), 0.0001);
    // Square pieces of the window meet edge to edge: no soft outline.
    float cover = uRadius > 0.0 ? clamp(0.5 - d / soft, 0.0, 1.0) : step(d, 0.0);
    if (cover <= 0.0) discard;
    vec2 at = clamp(vAt, vec2(0.0), size);

    // Both pictures keep their width on the sheet and hang from its top:
    // a list row unrolls into a page rather than stretching into one.
    vec3 color = uPaper;
    vec2 pq = vec2(at.x / size.x, at.y * uPageSize.x / (size.x * uPageSize.y));
    vec4 page = vec4(uPaper, 1.0);
    if (uHas.y > 0.5 && pq.y <= 1.0) {
        vec4 t = texture(uPage, pq, uBlur);
        page.rgb = t.rgb + uPaper * (1.0 - t.a);
    }
    vec4 piece = vec4(uPaper, 1.0);
    vec2 fq = vec2(at.x / size.x, at.y * uFromSize.x / (size.x * uFromSize.y));
    if (uHas.x > 0.5 && fq.y <= 1.0) {
        vec4 t = texture(uFrom, uFromUv.xy + fq * uFromUv.zw, uBlur);
        piece.rgb = t.rgb + uPaper * (1.0 - t.a);
    }
    color = mix(piece.rgb, page.rgb, uMix);

    // The fibres, and the light: 1.0 on a flat sheet facing the reader.
    float fibre = hash(floor(at * 1.5)) - 0.5 + 0.6 * (hash(floor(at * vec2(0.35, 2.0))) - 0.5);
    color *= 1.0 + uGrain * fibre;
    vec3 n = normalize(vNormal);
    if (!gl_FrontFacing) n = -n;
    float lit = clamp(dot(n, LIGHT) / LIGHT.z, 0.0, 1.35);
    color *= mix(1.0, lit, 0.62);
    vec3 half_way = normalize(LIGHT + vec3(0.0, 0.0, 1.0));
    float sheen = pow(max(dot(n, half_way), 0.0), 40.0) - pow(half_way.z, 40.0);
    color += max(sheen, 0.0) * 0.10;

    color += uGlow * uGrain * 4.0;
    color = mix(color, uFog.rgb, uFog.a * (1.0 - 0.45 * uGlow));
    // The account's color runs all round it, a light of its own that the
    // dark takes less of. Lit, it shines on the paper beside it too.
    vec3 line = mix(uEdge.rgb * (1.0 + 0.20 * uGlow) + 0.06 * uGlow, uFog.rgb, uFog.a * 0.45 * (1.0 - uGlow));
    float shine = exp(min(d + uLine, 0.0) / 9.0) * 0.34 * uGlow;
    float edge = smoothstep(-uLine - 0.5 * soft, -uLine + 0.5 * soft, d);
    color = mix(color, line, max(edge, shine) * uEdge.a);
    float a = cover * uAlpha;
    oColor = vec4(color * a, a);
}
