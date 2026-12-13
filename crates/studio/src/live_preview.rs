use std::{
    borrow::Cow,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use eframe::{
    egui::{CornerRadius, Rect, Ui, epaint::PaintCallbackInfo},
    egui_wgpu::{Callback, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor},
};
use m7wall_shared::{
    Kind, Scaling, Snapshot, Wallpaper,
    shaders::{VERTEX, uniforms},
};
use wgpu::*;

use crate::video_preview::VideoPreview;

pub struct Preview {
    gpu: RenderState,
    selected: String,
    pipeline: Option<Arc<Pipeline>>,
    video: Option<VideoPreview>,
    start: Instant,
    hovered: bool,
    started: bool,
    worker: Option<JoinHandle<()>>,
    shader_result: Option<mpsc::Receiver<Option<Arc<Pipeline>>>>,
}

impl Preview {
    pub fn new(gpu: RenderState) -> Self {
        Self {
            gpu,
            selected: String::new(),
            pipeline: None,
            video: None,
            start: Instant::now(),
            hovered: false,
            started: false,
            worker: None,
            shader_result: None,
        }
    }

    pub fn clear(&mut self) {
        self.selected.clear();
        self.pipeline = None;
        self.video = None;
        self.shader_result = None;
        self.started = false;
    }

    pub fn finish_frame(&mut self) {
        if !self.hovered && !self.selected.is_empty() {
            self.clear();
        }
        self.hovered = false;
    }

    pub fn paint(
        &mut self,
        ui: &Ui,
        rect: Rect,
        radius: CornerRadius,
        item: &Wallpaper,
        snapshot: &Snapshot,
    ) -> bool {
        if item.id != self.selected {
            self.clear();
            self.selected.clone_from(&item.id);
            self.start = Instant::now();
        }
        self.hovered = true;
        if !self.started {
            if self.start.elapsed() < Duration::from_millis(85)
                || self.worker.as_ref().is_some_and(|w| !w.is_finished())
            {
                ui.ctx().request_repaint_after(Duration::from_millis(25));
                return false;
            }
            self.started = true;
            let Some(path) = item.path.clone() else {
                return false;
            };
            let ctx = ui.ctx().clone();
            if item.kind.video() {
                let (video, worker) = VideoPreview::new(
                    path,
                    [item.width, item.height],
                    snapshot.displays.first().map(|d| [d.width, d.height]),
                    ctx,
                );
                self.video = Some(video);
                self.worker = Some(worker);
            } else {
                let gpu = self.gpu.clone();
                let kind = item.kind;
                let (tx, rx) = mpsc::channel();
                self.shader_result = Some(rx);
                self.worker = Some(thread::spawn(move || {
                    let code = if kind == Kind::Wgsl {
                        fs::metadata(&path)
                            .ok()
                            .filter(|m| m.len() <= 512 * 1024)
                            .and_then(|_| fs::read_to_string(path).ok())
                            .map(|s| ShaderSource::Wgsl(Cow::Owned(s)))
                    } else {
                        compile_hlsl(&path).map(|s| ShaderSource::SpirV(Cow::Owned(s)))
                    };
                    let pipeline = code
                        .and_then(|code| Pipeline::new(&gpu, code))
                        .map(Arc::new);
                    let _ = tx.send(pipeline);
                    ctx.request_repaint();
                }));
            }
        }
        if let Some(result) = self
            .shader_result
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.pipeline = result;
            self.shader_result = None;
        }
        if item.kind.video() {
            return self
                .video
                .as_mut()
                .is_some_and(|preview| preview.paint(ui, rect, radius));
        }
        let Some(pipeline) = self.pipeline.clone() else {
            return false;
        };
        let scale = ui.ctx().pixels_per_point();
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let inside = pointer.is_some_and(|position| rect.contains(position));
        let mouse = pointer.map_or([0.0, 0.0], |position| {
            [
                (position.x - rect.left()) / rect.width().max(1.0),
                (position.y - rect.top()) / rect.height().max(1.0),
            ]
        });
        let config = &snapshot.config;
        let data = uniforms(
            [
                (rect.width() * scale).round() as u32,
                (rect.height() * scale).round() as u32,
            ],
            self.start.elapsed().as_secs_f32() * config.shader_speed,
            config.shader_color,
            snapshot.telemetry.audio,
            [
                mouse[0],
                mouse[1],
                ui.input(|i| i.pointer.primary_down()) as u8 as f32,
                inside as u8 as f32,
            ],
            Scaling::Fill,
            item.width as f32 / item.height.max(1) as f32,
        );
        ui.painter()
            .add(Callback::new_paint_callback(rect, Draw { pipeline, data }));
        ui.ctx().request_repaint_after(Duration::from_millis(42));
        true
    }
}

struct Pipeline {
    shader: RenderPipeline,
    group: BindGroup,
    uniform: Buffer,
}

impl Pipeline {
    fn new(gpu: &RenderState, code: ShaderSource<'_>) -> Option<Self> {
        let device = &gpu.device;
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let vertex = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Preview triangle"),
            source: ShaderSource::Wgsl(VERTEX.into()),
        });
        let fragment = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Preview fragment"),
            source: code,
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: Some("Preview uniforms"),
            size: 80,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                count: None,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(80),
                },
            }],
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &bindings,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let shader = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Live studio preview"),
            layout: Some(&layout),
            vertex: VertexState {
                module: &vertex,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &fragment,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(gpu.target_format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        pollster::block_on(validation.pop())
            .is_none()
            .then_some(Self {
                shader,
                group,
                uniform,
            })
    }
}

fn compile_hlsl(path: &Path) -> Option<Vec<u32>> {
    if fs::metadata(path).ok()?.len() > 512 * 1024 {
        return None;
    }
    let compiler = std::env::var_os("M7WALL_DXC")
        .map(PathBuf::from)
        .or_else(|| {
            let current = std::env::current_exe().ok()?;
            let compiler = current.parent()?.join("tools/dxc/dxc.exe");
            compiler.is_file().then_some(compiler)
        })
        .or_else(|| {
            let compiler = PathBuf::from(std::env::var_os("VULKAN_SDK")?).join("Bin/dxc.exe");
            compiler.is_file().then_some(compiler)
        })
        .or_else(|| {
            std::env::var_os("PATH").and_then(|paths| {
                std::env::split_paths(&paths)
                    .map(|directory| directory.join("dxc.exe"))
                    .find(|candidate| candidate.is_file())
            })
        })?;
    let temporary = tempfile::tempdir().ok()?;
    let output = temporary.path().join("preview.spv");
    let result = Command::new(compiler)
        .args([
            "-spirv",
            "-fvk-use-dx-layout",
            "-T",
            "ps_6_0",
            "-E",
            "fs_main",
            "-Fo",
        ])
        .arg(&output)
        .arg(path)
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    Some(
        fs::read(output)
            .ok()?
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect(),
    )
}

struct Draw {
    pipeline: Arc<Pipeline>,
    data: [f32; 20],
}

impl CallbackTrait for Draw {
    fn prepare(
        &self,
        _: &Device,
        queue: &Queue,
        _: &ScreenDescriptor,
        _: &mut CommandEncoder,
        _: &mut CallbackResources,
    ) -> Vec<CommandBuffer> {
        queue.write_buffer(&self.pipeline.uniform, 0, bytemuck::cast_slice(&self.data));
        Vec::new()
    }

    fn paint(&self, _: PaintCallbackInfo, pass: &mut RenderPass<'static>, _: &CallbackResources) {
        pass.set_pipeline(&self.pipeline.shader);
        pass.set_bind_group(0, &self.pipeline.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
