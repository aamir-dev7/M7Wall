#version 300 es
precision highp float;

in vec2 vUv;
out vec4 fragColor;

uniform vec4 uViewport;
uniform vec4 uTint;
uniform vec4 uAudio;
uniform vec4 uGeometry;
uniform vec4 uMouse;

float hash21(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
        mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x),
        u.y
    );
}

float fbm(vec2 p, int octaves) {
    float v = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        if (i >= octaves) break;
        v += amp * noise(p);
        p = vec2(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 2.03 + vec2(1.7, 9.2);
        amp *= 0.52;
    }
    return v;
}

float starLayer(vec2 p, float scale, float t, float seed) {
    vec2 g = p * scale + seed;
    vec2 id = floor(g);
    float rnd = hash21(id);
    float star = smoothstep(0.965, 1.0, rnd);
    vec2 center = vec2(hash21(id + 2.7), hash21(id + 9.3)) * 0.6 + 0.2;
    float d = length(fract(g) - center);
    float tw = 0.6 + 0.4 * sin(t * (1.0 + rnd * 3.0) + rnd * 80.0);
    return star * exp(-d * d * 26.0) * tw;
}

void main() {
    float t = uViewport.z;
    float aspect = max(uViewport.w, 0.001);
    vec2 p = (vUv - 0.5) * uGeometry.xy + 0.5;
    if (p.x < 0.0 || p.y < 0.0 || p.x > 1.0 || p.y > 1.0) {
        fragColor = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }
    vec2 mp = (uMouse.xy - 0.5) * uGeometry.xy + 0.5;
    float onDisplay = uMouse.w;
    float pressed = uMouse.z * onDisplay;
    vec2 look = (mp - 0.5) * onDisplay;

    vec2 q = vec2(p.x * aspect, p.y);
    vec2 np = q * 1.8 + vec2(t * 0.016, -t * 0.011);
    float warp1 = fbm(np + vec2(0.0, t * 0.03), 4);
    float warp2 = fbm(np + vec2(warp1 * 2.2 + 3.1, warp1 * 1.6 + 1.3) - vec2(0.0, t * 0.02), 4);
    float cloud = fbm(np + 2.4 * vec2(warp2, warp1), 4);

    vec3 col = vec3(0.012, 0.010, 0.030);
    col = mix(col, vec3(0.16, 0.05, 0.38), smoothstep(0.25, 0.75, cloud));
    col = mix(col, vec3(0.02, 0.30, 0.42), smoothstep(0.35, 0.85, warp2) * smoothstep(0.7, 0.3, cloud));
    col += vec3(0.72, 0.16, 0.48) * pow(clamp(cloud, 0.0, 1.0), 3.0) * 0.9;

    vec2 md2 = q - vec2(mp.x * aspect, mp.y);
    float md = length(md2);
    col += vec3(0.45, 0.30, 0.85) * pressed * exp(-md * md * 14.0) * 0.35;
    col *= 1.0 + uAudio.x * 0.55 + uAudio.w * 0.2;

    float stars = 0.0;
    stars += starLayer(q + look * 0.010, 55.0, t, 3.1) * 0.5;
    stars += starLayer(q + look * 0.028, 95.0, t, 7.7) * 0.85;
    stars += starLayer(q + look * 0.055, 170.0, t, 13.3) * 1.25;
    col += vec3(0.90, 0.94, 1.0) * stars * (1.0 + uAudio.z * 0.5);
    col += vec3(0.65, 0.75, 1.0) * starLayer(q + look * 0.04, 260.0, t, 21.9) * 0.5;

    float slot = floor(t / 9.0);
    float phase = fract(t / 9.0);
    float hasStar = step(0.45, fract(slot * 0.618));
    vec2 head = vec2(fract(slot * 0.37) * 0.7 + 0.15, 0.95 - fract(slot * 0.53) * 0.25);
    vec2 tail = head + vec2(-0.28, 0.16);
    vec2 hp = head - vec2(phase * 0.85, -phase * 0.45);
    vec2 seg = hp - tail;
    float along = clamp(dot(q - tail, seg) / max(dot(seg, seg), 1e-5), 0.0, 1.0);
    float streak = (1.0 - smoothstep(0.0, 0.006, length(q - (tail + seg * along)))) * hasStar
        * smoothstep(0.0, 0.15, phase) * (1.0 - smoothstep(0.55, 0.8, phase));
    col += vec3(0.9, 0.95, 1.0) * streak * (1.0 - along * 0.7) * 1.5;

    col += vec3(0.35, 0.30, 0.65) * exp(-md * md * 22.0) * (0.10 + onDisplay * 0.25 + pressed * 0.5);
    vec2 vc = p - 0.5;
    col *= clamp(1.0 - dot(vc, vc) * 0.7, 0.0, 1.0);
    float dither = (hash21(floor(vUv * uViewport.xy)) - 0.5) * (1.0 / 255.0);
    fragColor = vec4(clamp(col + dither, vec3(0.0), vec3(1.0)) * uTint.rgb, 1.0);
}
