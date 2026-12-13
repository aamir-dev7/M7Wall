use crate::Scaling;

pub const VERTEX: &str = r"
struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> Varyings {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(uv * vec2f(2, -2) + vec2f(-1, 1), 0, 1), uv);
}";

pub fn uniforms(
    dimensions: [u32; 2],
    seconds: f32,
    tint: [u8; 3],
    audio: [f32; 4],
    mouse: [f32; 4],
    scaling: Scaling,
    source_aspect: f32,
) -> [f32; 20] {
    let [w, h] = dimensions;
    let aspect = w as f32 / h.max(1) as f32;
    let ratio = aspect / source_aspect;
    let (sx, sy) = match scaling {
        Scaling::Fill | Scaling::Span => (ratio.min(1.0), ratio.recip().min(1.0)),
        Scaling::Fit => (ratio.max(1.0), ratio.recip().max(1.0)),
        Scaling::Stretch => (1.0, 1.0),
    };
    [
        w as f32,
        h as f32,
        seconds,
        aspect,
        tint[0] as f32 / 255.0,
        tint[1] as f32 / 255.0,
        tint[2] as f32 / 255.0,
        1.0,
        audio[0],
        audio[1],
        audio[2],
        audio[3],
        sx,
        sy,
        0.0,
        0.0,
        mouse[0],
        mouse[1],
        mouse[2],
        mouse[3],
    ]
}
