// The paper's face. It starts as a piece of the window (uFrom) and becomes
// the page (uPage); at rest, flat and lit from the front, it is exactly the
// page's own pixels, since the live message is laid over it there.
in vec2 vAt;
in vec3 vNormal;
out vec4 oColor;

uniform vec4 uRect;
uniform sampler2D uFrom;
uniform sampler2D uPage;
uniform sampler2D uWas;     // the page it had before, while uTurn is under 1
uniform sampler2D uName;    // the strip along its top that says what it is
uniform sampler2D uNameWas; // the one it had before, while uNameTurn is under 1
uniform float uNameTurn;
uniform sampler2D uHead;    // and the heading it has while pulled up
uniform vec2 uHeadSize;
uniform float uHeaded;    // how much of that shows
uniform vec4 uFromUv;     // the piece, in the window's still
uniform vec2 uFromSize;   // and its size in pixels
uniform vec2 uPageSize;
uniform vec2 uWasSize;
uniform vec2 uNameSize;
uniform vec4 uHas;        // whether each picture is there: piece, page, was, name
uniform float uTurn;
uniform float uNamed;     // how much of the strip shows
uniform float uMix;       // 0 the piece, 1 the page
uniform vec3 uPaper;
uniform float uRadius;
uniform float uAlpha;
uniform float uBlur;
uniform vec4 uFog;        // the room's color, and how much of it
uniform sampler2D uBare;   // the room with nothing in it
uniform float uSee;       // how much of that shows through
uniform float uGrain;
uniform float uBehind;    // 0 for the one in front, 1 for those behind it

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

// A picture as wide as the sheet that hangs from its top.
vec3 hung(sampler2D picture, vec2 there, vec2 at, float has) {
    vec2 q = vec2(at.x / uRect.z, at.y * there.x / (uRect.z * there.y));
    // It is a whole number of pixels high, which may be a little less than the
    // sheet: its last row goes on to the edge, or the paper would show there.
    if (has < 0.5 || q.y > 1.0 + 1.0 / there.y) return uPaper;
    vec4 t = texture(picture, q, uBlur);
    return t.rgb + uPaper * (1.0 - t.a);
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
    vec3 page = hung(uPage, uPageSize, at, uHas.y);
    if (uTurn < 1.0) page = mix(hung(uWas, uWasSize, at, uHas.z), page, uTurn);
    float strip = at.y * uNameSize.x / (size.x * uNameSize.y);
    if (uNamed > 0.0 && uHas.w > 0.5 && strip <= 1.0) {
        vec2 q = vec2(at.x / size.x, strip);
        vec4 t = texture(uName, q, uBlur);
        if (uNameTurn < 1.0) t = mix(texture(uNameWas, q, uBlur), t, uNameTurn);
        t *= uNamed;
        page = t.rgb + page * (1.0 - t.a);
    }
    float head = at.y * uHeadSize.x / (size.x * uHeadSize.y);
    if (uHeaded > 0.0 && head <= 1.0) {
        page = mix(page, texture(uHead, vec2(at.x / size.x, head)).rgb, uHeaded);
    }
    vec4 piece = vec4(uPaper, 1.0);
    vec2 fq = vec2(at.x / size.x, at.y * uFromSize.x / (size.x * uFromSize.y));
    if (uHas.x > 0.5 && fq.y <= 1.0) {
        vec4 t = texture(uFrom, uFromUv.xy + fq * uFromUv.zw, uBlur);
        piece.rgb = t.rgb + uPaper * (1.0 - t.a);
    }
    color = mix(piece.rgb, page, uMix);

    // The fibres, and the light: 1.0 on a flat sheet facing the reader.
    float fibre = hash(floor(at * 1.5)) - 0.5 + 0.6 * (hash(floor(at * vec2(0.35, 2.0))) - 0.5);
    color *= 1.0 + uGrain * fibre;
    vec3 n = normalize(vNormal);
    if (!gl_FrontFacing) n = -n;
    // White has nothing above it: lit any more, pale print would be lost.
    float pale = smoothstep(0.4, 0.9, dot(uPaper, vec3(0.30, 0.59, 0.11)));
    float most = mix(1.35, 1.0, pale);
    float lit = clamp(dot(n, LIGHT) / LIGHT.z, 0.0, most);
    color *= mix(1.0, lit, 0.62);
    vec3 half_way = normalize(LIGHT + vec3(0.0, 0.0, 1.0));
    float sheen = pow(max(dot(n, half_way), 0.0), 40.0) - pow(half_way.z, 40.0);
    color += max(sheen, 0.0) * 0.10 * (1.0 - pale);

    color = mix(color, uFog.rgb, uFog.a);
    // Dark sheets one behind the other in a dark room would run into one:
    // there each is a little lighter toward its top, with no line anywhere.
    vec3 gray = vec3(0.30, 0.59, 0.11);
    float dark = (1.0 - smoothstep(0.15, 0.45, dot(uPaper, gray))) * (1.0 - smoothstep(0.05, 0.12, dot(uFog.rgb, gray)));
    color += dark * uBehind * uMix * 0.11 * exp(-at.y / 13.0);
    // Not what stands behind it: one text through another cannot be read.
    if (uSee > 0.0) color = mix(color, texelFetch(uBare, ivec2(gl_FragCoord.xy), 0).rgb, uSee);
    float a = cover * uAlpha;
    oColor = vec4(color * a, a);
}
