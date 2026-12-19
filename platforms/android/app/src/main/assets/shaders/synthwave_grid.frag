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
    float horizon = 0.42 + look.y * 0.03;

    float skyGrad = clamp((p.y - horizon) / (1.0 - horizon), 0.0, 1.0);
    vec3 col = mix(vec3(0.98, 0.45, 0.20), vec3(0.35, 0.08, 0.55), smoothstep(0.0, 0.45, skyGrad));
    col = mix(col, vec3(0.05, 0.02, 0.16), smoothstep(0.4, 1.0, skyGrad));

    vec2 cell = floor(q * 180.0);
    float rnd = hash21(cell);
    float star = step(0.996, rnd) * smoothstep(0.55, 0.95, skyGrad);
    col += vec3(0.9, 0.9, 1.0) * star * (0.5 + 0.5 * sin(t * 3.0 + rnd * 70.0));

    vec2 sunC = vec2(0.5 * aspect + look.x * 0.25, horizon + 0.10);
    float sunR = 0.21 * (1.0 + uAudio.x * 0.06);
    float sd = length(q - sunC);
    float inside = 1.0 - smoothstep(sunR - 0.004, sunR + 0.004, sd);
    float stripeBand = floor((q.y - (sunC.y - sunR)) * 26.0);
    float stripeCut = step((sunC.y - q.y) / sunR, 0.35)
        * step(fract(stripeBand * 0.5 + t * 0.25), 0.18 + (sunC.y - q.y) / sunR * 0.35);
    vec3 sunCol = mix(
        vec3(1.0, 0.85, 0.25),
        vec3(1.0, 0.25, 0.55),
        clamp((q.y - sunC.y) / sunR * 0.5 + 0.5, 0.0, 1.0)
    );
    col = mix(col, sunCol * (1.25 + uAudio.x * 0.5), inside * (1.0 - stripeCut));
    col += vec3(1.0, 0.4, 0.6) * exp(-sd * sd * 30.0) * 0.45 * (1.0 + uAudio.x * 0.6);

    if (p.y < horizon) {
        float depth = clamp((horizon - p.y) / horizon, 0.0, 1.0);
        float persp = 1.0 / (depth + 0.06);
        vec2 guv = vec2(
            (p.x - 0.5) * persp * 1.4 + look.x * persp * 0.15,
            persp * 0.55 - t * (0.35 + pressed * 0.4) + uAudio.w * 0.05
        );
        vec2 grid = abs(fract(guv) - 0.5);
        float gridLine = 1.0 - smoothstep(0.0, 0.08, min(grid.x, grid.y));
        float fade = exp(-depth * 2.2);
        vec3 floorCol = mix(vec3(0.05, 0.01, 0.12), vec3(0.02, 0.0, 0.05), depth);
        float wave = pressed * exp(-abs(fract(depth * 1.6 - t * 0.8)) * 6.0);
        vec3 gridCol = vec3(0.15, 0.85, 1.0) * (0.8 + uAudio.z * 0.7 + wave * 1.5);
        floorCol += gridCol * gridLine * fade;
        floorCol += vec3(1.0, 0.35, 0.65) * exp(-depth * 5.0) * (0.25 + uAudio.x * 0.3);
        col = mix(floorCol, col, smoothstep(horizon - 0.004, horizon + 0.004, p.y));
    }

    vec2 md2 = q - vec2(mp.x * aspect, mp.y);
    col += vec3(1.0, 0.5, 0.8) * exp(-dot(md2, md2) * 30.0) * (0.08 + onDisplay * 0.20 + pressed * 0.45);
    vec2 vc = (p - 0.5) * vec2(aspect * 0.6, 1.0);
    col *= clamp(1.0 - dot(vc, vc) * 0.5, 0.0, 1.0);
    float dither = (hash21(floor(vUv * uViewport.xy)) - 0.5) * (1.0 / 255.0);
    fragColor = vec4(clamp(col + dither, vec3(0.0), vec3(1.0)) * uTint.rgb, 1.0);
}
