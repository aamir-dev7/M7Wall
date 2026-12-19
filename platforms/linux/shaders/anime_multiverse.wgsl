// M7Wallpaper Linux shader: anime_multiverse.wgsl
// Faithful port of assets/shaders/anime_multiverse.hlsl matching uniforms.wgsl.

struct WallpaperUniforms {
    viewport: vec4f, // xy = pixels, z = seconds, w = aspect
    tint: vec4f,
    audio: vec4f,    // bass / low-mid / high-mid / overall
    geometry: vec4f, // canvas scale for Fill/Fit/Stretch
    mouse: vec4f,    // xy = pointer uv, z = left button, w = pointer here
}
@group(0) @binding(0) var<uniform> m7: WallpaperUniforms;

fn hash21(p: vec2f) -> f32 {
    var p3 = fract(vec3f(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, vec3f(p3.y, p3.z, p3.x) + 33.33);
    return fract((p3.x + p3.y) * p3.z);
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

fn fbm(p_in: vec2f) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 3; i = i + 1) {
        v += amp * noise(p);
        p = vec2f(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 2.07 + vec2f(1.3, 7.1);
        amp *= 0.5;
    }
    return v;
}

fn fire_ramp(temp_in: f32) -> vec3f {
    let temp = clamp(temp_in, 0.0, 1.0);
    var c = mix(vec3f(0.35, 0.03, 0.0), vec3f(0.95, 0.35, 0.03), smoothstep(0.05, 0.45, temp));
    c = mix(c, vec3f(1.0, 0.75, 0.25), smoothstep(0.45, 0.8, temp));
    return mix(c, vec3f(1.0, 0.97, 0.88), smoothstep(0.8, 1.0, temp));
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
    let pd = vec2f((p.x - mp.x) * aspect, p.y - mp.y);
    let md = length(pd);

    var sp = p;
    let lens = pressed * smoothstep(0.55, 0.0, md);
    sp += normalize(pd + vec2f(1e-5)) * lens * lens * 0.05;

    let horizon = 0.36;
    let q = vec2f(sp.x * aspect, sp.y);
    let sky_grad = clamp((sp.y - horizon) / 0.64, 0.0, 1.0);
    var col = mix(
        vec3f(0.11, 0.14, 0.18),
        vec3f(0.045, 0.06, 0.10),
        smoothstep(0.0, 0.4, sky_grad),
    );
    col = mix(col, vec3f(0.015, 0.02, 0.04), smoothstep(0.3, 1.0, sky_grad));

    let moon_pos = vec2f(-0.30, 0.78);
    let m_dist = length(q - moon_pos);
    let rings = abs(sin(m_dist * 46.0));
    let ring_line = (1.0 - smoothstep(0.0, 0.10, rings)) * (1.0 - smoothstep(0.03, 0.22, m_dist));
    col += vec3f(0.30, 0.20, 0.50) * ring_line * 0.8;
    col += vec3f(0.85, 0.88, 1.0) * (1.0 - smoothstep(0.045, 0.06, m_dist)) * 0.9;
    col += vec3f(0.35, 0.38, 0.55) * exp(-m_dist * 6.0) * 0.5;

    let cell = floor(q * 160.0);
    let star_rnd = hash21(cell);
    let star = step(0.997, star_rnd) * smoothstep(0.35, 0.8, sky_grad);
    col += vec3f(0.8, 0.85, 1.0) * star * (0.5 + 0.5 * sin(t * 2.0 + star_rnd * 60.0));

    if sp.y < horizon {
        let depth = clamp((horizon - sp.y) / 0.36, 0.0, 1.0);
        let persp = 1.0 / (depth + 0.08);
        let wuv = vec2f(sp.x * persp * 1.4, persp * 2.2 + t * 0.55);
        let w1 = noise(wuv * vec2f(1.5, 3.0));
        let w2 = noise(wuv * vec2f(3.2, 6.5) - vec2f(t * 0.3, 0.0));
        var water = mix(vec3f(0.05, 0.08, 0.12), vec3f(0.01, 0.02, 0.04), depth);
        let crest = smoothstep(0.62, 0.85, w1 * 0.65 + w2 * 0.35) * (1.0 - depth * 0.8);
        water += vec3f(0.30, 0.38, 0.50) * crest * 0.7;
        let glit = smoothstep(0.75, 0.98, noise(vec2f(sp.x * 90.0, persp * 6.0 - t * 1.5)));
        water += vec3f(0.45, 0.5, 0.65) * glit * exp(-abs(sp.x - 0.20) * 5.0) * (1.0 - depth);
        let hor_aa = smoothstep(horizon - 0.004, horizon + 0.004, sp.y);
        col = mix(water, col, hor_aa);
    }

    let mist = fbm(vec2f(q.x * 1.6 + t * 0.03, sp.y * 5.0));
    col += vec3f(0.10, 0.13, 0.18) * mist * smoothstep(0.25, 0.55, sky_grad) * (1.0 - sky_grad) * 0.5;

    let bass = m7.audio.x;
    let orb_pulse = 0.85 + 0.30 * sin(t * 6.0) + bass * 0.8;
    let orb_r = mix(0.030, 0.085, pressed) * orb_pulse;
    if on_display > 0.5 {
        let ang = atan2(pd.y, pd.x);
        let spiral = abs(sin(ang * 3.0 + md * 60.0 - t * (6.0 + pressed * 22.0)));
        let filaments = smoothstep(0.55, 0.95, spiral);
        let orb_core = smoothstep(orb_r, orb_r * 0.25, md);
        let orb_glow = exp(-md * md / max(orb_r * orb_r * 2.2, 1e-5));
        let orb_col = mix(vec3f(0.15, 0.5, 1.0), vec3f(0.7, 0.95, 1.0), filaments);
        col += orb_col * orb_glow * (0.35 + pressed * 0.9);
        col = mix(col, orb_col * 1.2 + vec3f(0.9), orb_core * (0.35 + pressed * 0.55) * filaments);
        col += vec3f(0.9, 0.98, 1.0) * exp(-md * md * 900.0) * (0.4 + pressed * 1.2);

        let ring_phase = fract(t * 0.9 - md * 2.4);
        let ring = (1.0 - smoothstep(0.0, 0.03, abs(md - ring_phase * 0.4))) * pressed;
        col += vec3f(0.55, 0.85, 1.0) * ring * (1.0 - ring_phase) * 1.2;

        for (var i = 0; i < 5; i = i + 1) {
            let fi = f32(i);
            let speed = 2.2 + fi * 0.7;
            let radius = 0.035 + 0.016 * fract(fi * 0.37);
            let a = t * speed + fi * 1.2566;
            let wisp_pos = vec2f(cos(a) * radius * aspect, sin(a * 1.3) * radius) + pd;
            let wd = length(wisp_pos);
            let wob = noise(vec2f(ang * 2.0 + t * 3.0, md * 30.0 - t * 4.0));
            let flame = exp(-wd * wd * 1400.0) * (0.6 + 0.4 * wob);
            col += fire_ramp(0.35 + 0.65 * exp(-wd * 18.0)) * flame * (0.8 + pressed * 0.9);
        }
    }

    let vc = sp - 0.5;
    let vc_scaled = vc * vec2f(aspect, 1.0);
    col *= clamp(1.0 - dot(vc_scaled, vc_scaled) * 0.55, 0.0, 1.0);
    col = (col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14);
    let dither = (hash21(floor(uv * m7.viewport.xy)) - 0.5) * (1.0 / 255.0);
    return vec4f(clamp(col + dither, vec3f(0.0), vec3f(1.0)) * m7.tint.rgb, 1.0);
}
