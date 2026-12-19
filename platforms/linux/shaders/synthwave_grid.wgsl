// M7Wallpaper Linux shader: synthwave_grid.wgsl
// Faithful port of assets/shaders/synthwave_grid.hlsl matching uniforms.wgsl.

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
    let horizon = 0.42 + look.y * 0.03;

    let sky_grad = clamp((p.y - horizon) / (1.0 - horizon), 0.0, 1.0);
    var col = mix(
        vec3f(0.98, 0.45, 0.20),
        vec3f(0.35, 0.08, 0.55),
        smoothstep(0.0, 0.45, sky_grad),
    );
    col = mix(col, vec3f(0.05, 0.02, 0.16), smoothstep(0.4, 1.0, sky_grad));

    let cell = floor(q * 180.0);
    let rnd = hash21(cell);
    let star = step(0.996, rnd) * smoothstep(0.55, 0.95, sky_grad);
    col += vec3f(0.9, 0.9, 1.0) * star * (0.5 + 0.5 * sin(t * 3.0 + rnd * 70.0));

    let sun_c = vec2f(0.5 * aspect + look.x * 0.25, horizon + 0.10);
    let sun_r = 0.21 * (1.0 + m7.audio.x * 0.06);
    let sd = length(q - sun_c);
    let inside = 1.0 - smoothstep(sun_r - 0.004, sun_r + 0.004, sd);
    let stripe_band = floor((q.y - (sun_c.y - sun_r)) * 26.0);
    let stripe_cut = step((sun_c.y - q.y) / sun_r, 0.35)
        * step(fract(stripe_band * 0.5 + t * 0.25), 0.18 + (sun_c.y - q.y) / sun_r * 0.35);
    let sun_mask = inside * (1.0 - stripe_cut);
    let sun_col = mix(
        vec3f(1.0, 0.85, 0.25),
        vec3f(1.0, 0.25, 0.55),
        clamp((q.y - sun_c.y) / sun_r * 0.5 + 0.5, 0.0, 1.0),
    );
    col = mix(col, sun_col * (1.25 + m7.audio.x * 0.5), sun_mask);
    col += vec3f(1.0, 0.4, 0.6) * exp(-sd * sd * 30.0) * 0.45 * (1.0 + m7.audio.x * 0.6);

    if p.y < horizon {
        let depth = clamp((horizon - p.y) / horizon, 0.0, 1.0);
        let persp = 1.0 / (depth + 0.06);
        let guv = vec2f(
            (p.x - 0.5) * persp * 1.4 + look.x * persp * 0.15,
            persp * 0.55 - t * (0.35 + pressed * 0.4) + m7.audio.w * 0.05,
        );
        let grid = abs(fract(guv) - 0.5);
        let grid_line = 1.0 - smoothstep(0.0, 0.08, min(grid.x, grid.y));
        let fade = exp(-depth * 2.2);
        var floor_col = mix(vec3f(0.05, 0.01, 0.12), vec3f(0.02, 0.0, 0.05), depth);
        let wave = pressed * exp(-abs(fract(depth * 1.6 - t * 0.8)) * 6.0);
        let grid_col = vec3f(0.15, 0.85, 1.0) * (0.8 + m7.audio.z * 0.7 + wave * 1.5);
        floor_col += grid_col * grid_line * fade;
        floor_col += vec3f(1.0, 0.35, 0.65) * exp(-depth * 5.0) * (0.25 + m7.audio.x * 0.3);
        let hor_aa = smoothstep(horizon - 0.004, horizon + 0.004, p.y);
        col = mix(floor_col, col, hor_aa);
    }

    let md2 = q - vec2f(mp.x * aspect, mp.y);
    col += vec3f(1.0, 0.5, 0.8) * exp(-dot(md2, md2) * 30.0) * (0.08 + on_display * 0.20 + pressed * 0.45);

    let vc = p - 0.5;
    let vc_scaled = vc * vec2f(aspect * 0.6, 1.0);
    col *= clamp(1.0 - dot(vc_scaled, vc_scaled) * 0.5, 0.0, 1.0);
    let dither = (hash21(floor(uv * m7.viewport.xy)) - 0.5) * (1.0 / 255.0);
    return vec4f(clamp(col + dither, vec3f(0.0), vec3f(1.0)) * m7.tint.rgb, 1.0);
}
