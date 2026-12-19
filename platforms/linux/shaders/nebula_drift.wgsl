// M7Wallpaper Linux shader: nebula_drift.wgsl
// Faithful port of assets/shaders/nebula_drift.hlsl matching uniforms.wgsl.

struct WallpaperUniforms {
    viewport: vec4f,
    tint: vec4f,
    audio: vec4f,
    geometry: vec4f,
    mouse: vec4f,
}
@group(0) @binding(0) var<uniform> m7: WallpaperUniforms;

fn hash21(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2f(1.0, 0.0)), u.x),
        mix(hash21(i + vec2f(0.0, 1.0)), hash21(i + vec2f(1.0, 1.0)), u.x),
        u.y,
    );
}

fn fbm(p_in: vec2f, octaves: i32) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 5; i = i + 1) {
        if i >= octaves {
            break;
        }
        v += amp * noise(p);
        p = vec2f(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 2.03 + vec2f(1.7, 9.2);
        amp *= 0.52;
    }
    return v;
}

fn star_layer(p: vec2f, scale: f32, t: f32, seed: f32) -> f32 {
    let g = p * scale + seed;
    let id = floor(g);
    let rnd = hash21(id);
    let star = smoothstep(0.965, 1.0, rnd);
    let center = vec2f(hash21(id + 2.7), hash21(id + 9.3)) * 0.6 + 0.2;
    let d = length(fract(g) - center);
    let tw = 0.6 + 0.4 * sin(t * (1.0 + rnd * 3.0) + rnd * 80.0);
    return star * exp(-d * d * 26.0) * tw;
}

@fragment
fn fs_main(@location(0) uv: vec2f) -> @location(0) vec4f {
    let t = m7.viewport.z;
    let aspect = max(m7.viewport.w, 0.001);
    let p = (uv - 0.5) * m7.geometry.xy + 0.5;
    if any(p < vec2f(0.0)) || any(p > vec2f(1.0)) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let mp = (m7.mouse.xy - 0.5) * m7.geometry.xy + 0.5;
    let on_display = m7.mouse.w;
    let pressed = m7.mouse.z * on_display;
    let look = (mp - 0.5) * on_display;

    let q = vec2f(p.x * aspect, p.y);
    let np = q * 1.8 + vec2f(t * 0.016, -t * 0.011);
    let warp1 = fbm(np + vec2f(0.0, t * 0.03), 4);
    let warp2 = fbm(np + vec2f(warp1 * 2.2 + 3.1, warp1 * 1.6 + 1.3) - vec2f(0.0, t * 0.02), 4);
    let cloud = fbm(np + 2.4 * vec2f(warp2, warp1), 4);

    let deep_space = vec3f(0.012, 0.010, 0.030);
    let col_a = vec3f(0.16, 0.05, 0.38);
    let col_b = vec3f(0.02, 0.30, 0.42);
    let col_c = vec3f(0.72, 0.16, 0.48);
    var col = deep_space;
    col = mix(col, col_a, smoothstep(0.25, 0.75, cloud));
    col = mix(col, col_b, smoothstep(0.35, 0.85, warp2) * smoothstep(0.7, 0.3, cloud));
    col += col_c * pow(clamp(cloud, 0.0, 1.0), 3.0) * 0.9;

    let md2 = q - vec2f(mp.x * aspect, mp.y);
    let md = length(md2);
    let well = pressed * exp(-md * md * 14.0);
    col += vec3f(0.45, 0.30, 0.85) * well * 0.35;

    let pulse = 1.0 + m7.audio.x * 0.55 + m7.audio.w * 0.2;
    col *= pulse;

    var stars = 0.0;
    stars += star_layer(q + look * 0.010, 55.0, t, 3.1) * 0.5;
    stars += star_layer(q + look * 0.028, 95.0, t, 7.7) * 0.85;
    stars += star_layer(q + look * 0.055, 170.0, t, 13.3) * 1.25;
    col += vec3f(0.90, 0.94, 1.0) * stars * (1.0 + m7.audio.z * 0.5);
    col += vec3f(0.65, 0.75, 1.0) * star_layer(q + look * 0.04, 260.0, t, 21.9) * 0.5;

    let slot = floor(t / 9.0);
    let phase = fract(t / 9.0);
    let has_star = step(0.45, fract(slot * 0.618));
    let head = vec2f(fract(slot * 0.37) * 0.7 + 0.15, 0.95 - fract(slot * 0.53) * 0.25);
    let tail = head + vec2f(-0.28, 0.16);
    let hp = head - vec2f(phase * 0.85, -phase * 0.45);
    let seg = hp - tail;
    let along = clamp(dot(q - tail, seg) / max(dot(seg, seg), 1e-5), 0.0, 1.0);
    let closest = tail + seg * along;
    let streak = (1.0 - smoothstep(0.0, 0.006, length(q - closest))) * has_star
        * smoothstep(0.0, 0.15, phase) * (1.0 - smoothstep(0.55, 0.8, phase));
    col += vec3f(0.9, 0.95, 1.0) * streak * (1.0 - along * 0.7) * 1.5;

    col += vec3f(0.35, 0.30, 0.65) * exp(-md * md * 22.0) * (0.10 + on_display * 0.25 + pressed * 0.5);

    let vc = p - 0.5;
    col *= clamp(1.0 - dot(vc, vc) * 0.7, 0.0, 1.0);
    let dither = (hash21(floor(uv * m7.viewport.xy)) - 0.5) * (1.0 / 255.0);
    return vec4f(clamp(col + dither, vec3f(0.0), vec3f(1.0)) * m7.tint.rgb, 1.0);
}
