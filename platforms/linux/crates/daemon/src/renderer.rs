use std::{borrow::Cow, fs, path::Path};

use anyhow::{Context, Result, bail};
use bytemuck::{Pod, Zeroable};
use m7wall_linux_shared::{Kind, Scaling, Wallpaper, append_log};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::arena::ArenaUniforms;

pub const SHADER_RONIN: &str = include_str!("../../../shaders/ronin_storm.wgsl");
pub const SHADER_VOID: &str = include_str!("../../../shaders/void_singularity.wgsl");
pub const SHADER_KOI: &str = include_str!("../../../shaders/koi_eclipse.wgsl");

const FULLSCREEN_VERTEX_WGSL: &str = r#"
struct VertexOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    let x = f32((idx << 1u) & 2u);
    let y = f32(idx & 2u);
    var out: VertexOut;
    out.pos = vec4f(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2f(x, y);
    return out;
}
"#;

const VIDEO_WGSL: &str = r#"
struct WallpaperUniforms {
    viewport: vec4f,
    tint: vec4f,
    audio: vec4f,
    geometry: vec4f,
    mouse: vec4f,
}

@group(0) @binding(0) var<uniform> m7: WallpaperUniforms;
@group(0) @binding(1) var y_tex: texture_2d<f32>;
@group(0) @binding(2) var u_tex: texture_2d<f32>;
@group(0) @binding(3) var v_tex: texture_2d<f32>;
@group(0) @binding(4) var frame_samp: sampler;

@fragment
fn fs_main(@location(0) uv: vec2f) -> @location(0) vec4f {
    let p = (uv - 0.5) * m7.geometry.xy + 0.5;
    if any(p < vec2f(0.0)) || any(p > vec2f(1.0)) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let sample_uv = vec2f(p.x, 1.0 - p.y);
    let y_raw = textureSample(y_tex, frame_samp, sample_uv).r;
    let u_raw = textureSample(u_tex, frame_samp, sample_uv).r;
    let v_raw = textureSample(v_tex, frame_samp, sample_uv).r;
    // BT.709 limited-range (Y: 16..235, U/V: 16..240) to RGB.
    let y = (y_raw - 16.0 / 255.0) * (255.0 / 219.0);
    let u = (u_raw - 128.0 / 255.0) * (255.0 / 224.0);
    let v = (v_raw - 128.0 / 255.0) * (255.0 / 224.0);
    let r = y + 1.5748 * v;
    let g = y - 0.187324 * u - 0.468124 * v;
    let b = y + 1.8556 * u;
    let rgb = clamp(vec3f(r, g, b), vec3f(0.0), vec3f(1.0)) * m7.tint.rgb;
    return vec4f(rgb, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct WallpaperUniforms {
    pub viewport: [f32; 4], // xy = pixels, z = seconds, w = aspect
    pub tint: [f32; 4],     // rgb = tint 0..1
    pub audio: [f32; 4],    // bass, low-mid, high-mid, overall
    pub geometry: [f32; 4], // canvas scale for Fill/Fit/Stretch
    pub mouse: [f32; 4],    // xy = uv, z = pressed, w = inside
}

impl Default for WallpaperUniforms {
    fn default() -> Self {
        Self {
            viewport: [1920.0, 1080.0, 0.0, 16.0 / 9.0],
            tint: [1.0, 1.0, 1.0, 1.0],
            audio: [0.0; 4],
            geometry: [1.0, 1.0, 0.0, 0.0],
            mouse: [0.5, 0.5, 0.0, 0.0],
        }
    }
}

pub fn compute_geometry(
    view_w: u32,
    view_h: u32,
    media_w: u32,
    media_h: u32,
    scaling: Scaling,
) -> [f32; 4] {
    let vw = view_w.max(1) as f32;
    let vh = view_h.max(1) as f32;
    let mw = media_w.max(1) as f32;
    let mh = media_h.max(1) as f32;
    let view_aspect = vw / vh;
    let media_aspect = mw / mh;
    match scaling {
        Scaling::Stretch | Scaling::Span => [1.0, 1.0, 0.0, 0.0],
        Scaling::Fill => {
            if view_aspect > media_aspect {
                [1.0, media_aspect / view_aspect, 0.0, 0.0]
            } else {
                [view_aspect / media_aspect, 1.0, 0.0, 0.0]
            }
        }
        Scaling::Fit => {
            if view_aspect > media_aspect {
                [view_aspect / media_aspect, 1.0, 0.0, 0.0]
            } else {
                [1.0, media_aspect / view_aspect, 0.0, 0.0]
            }
        }
    }
}

pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub vendor: String,
    pub backend: String,
    pub backend_kind: wgpu::Backends,
    pub lite: bool,
    pub ultra_lite: bool,
}

impl GpuContext {
    pub fn init() -> Result<Self> {
        // Initialize one backend per wgpu::Instance. With VULKAN | GL together,
        // wgpu 24 eagerly calls vkCreateXcbSurfaceKHR even when GLES is selected,
        // which panics with ERROR_OUT_OF_HOST_MEMORY on some Intel X11 setups.
        match Self::init_backend(wgpu::Backends::VULKAN) {
            Ok(ctx) => Ok(ctx),
            Err(vk_err) => {
                append_log(
                    "daemon.log",
                    "WARN",
                    &format!("Vulkan init unavailable ({vk_err:#}); trying GLES"),
                );
                Self::init_backend(wgpu::Backends::GL)
            }
        }
    }

    pub fn init_backend(backend_kind: wgpu::Backends) -> Result<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: backend_kind,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .or_else(|| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            }))
        })
        .with_context(|| format!("No {backend_kind:?} adapter available"))?;

        let info = adapter.get_info();
        let vendor = info.name.clone();
        let backend = format!("{:?}", info.backend);
        let lite = !matches!(info.device_type, wgpu::DeviceType::DiscreteGpu);
        let ultra_lite = lite && crate::media::is_ultra_lite_system();
        append_log(
            "daemon.log",
            "INFO",
            &format!(
                "Selected GPU adapter='{vendor}' backend={backend} type={:?} lite={lite} ultra_lite={ultra_lite}",
                info.device_type
            ),
        );
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("m7wall-device"),
                required_features: wgpu::Features::empty(),
                required_limits:
                    wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .context("Failed to create GPU device")?;

        let dev_err_logged = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = dev_err_logged.clone();
        device.on_uncaptured_error(Box::new(move |err| {
            if !flag.swap(true, std::sync::atomic::Ordering::Relaxed) {
                append_log("daemon.log", "ERROR", &format!("wgpu error: {err}"));
            }
        }));

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            vendor,
            backend,
            backend_kind,
            lite,
            ultra_lite,
        })
    }
}

fn configure_surface_checked(
    gpu: &GpuContext,
    surface: &wgpu::Surface<'_>,
    config: &wgpu::SurfaceConfiguration,
) -> Result<()> {
    if config.width == 0 || config.height == 0 {
        bail!("Invalid surface: zero-sized swapchain");
    }
    gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    gpu.device.push_error_scope(wgpu::ErrorFilter::Internal);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        surface.configure(&gpu.device, config);
    }));
    let int_err = pollster::block_on(gpu.device.pop_error_scope());
    let oom_err = pollster::block_on(gpu.device.pop_error_scope());
    let val_err = pollster::block_on(gpu.device.pop_error_scope());
    if outcome.is_err() {
        bail!("Surface::configure panicked");
    }
    if let Some(err) = val_err.or(oom_err).or(int_err) {
        bail!("Surface::configure failed: {err}");
    }
    Ok(())
}

fn panic_payload_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_owned()
    }
}

pub struct SurfaceRenderer {
    pub display_id: String,
    pub width: u32,
    pub height: u32,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    uniform_buf: wgpu::Buffer,
    arena_buf: wgpu::Buffer,
    shader_bgl: wgpu::BindGroupLayout,
    shader_bg: wgpu::BindGroup,
    ronin_bgl: wgpu::BindGroupLayout,
    ronin_bg: wgpu::BindGroup,
    video_bgl: wgpu::BindGroupLayout,
    video_bg: wgpu::BindGroup,
    video_y_tex: wgpu::Texture,
    video_u_tex: wgpu::Texture,
    video_v_tex: wgpu::Texture,
    video_tex_size: (u32, u32),
    sampler: wgpu::Sampler,
    vert_module: wgpu::ShaderModule,
    shader_pipeline: wgpu::RenderPipeline,
    video_pipeline: wgpu::RenderPipeline,
    active_key: String,
    is_video: bool,
    is_ronin: bool,
    pub last_shader_error: Option<String>,
}

impl SurfaceRenderer {
    /// # Safety
    /// The OS display and window handles must stay alive for the lifetime of `SurfaceRenderer`.
    pub unsafe fn new(
        gpu: &GpuContext,
        display_id: String,
        raw_display_handle: RawDisplayHandle,
        raw_window_handle: RawWindowHandle,
        width: u32,
        height: u32,
    ) -> Result<Self> {
        // Catch wgpu-hal panics (e.g., XcbSurface::create_xcb_surface ERROR_OUT_OF_HOST_MEMORY)
        // so the daemon can fall back from Vulkan to GLES cleanly instead of crashing.
        let surface_attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            gpu.instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle,
                    raw_window_handle,
                })
        }));
        let surface = match surface_attempt {
            Ok(Ok(s)) => s,
            Ok(Err(err)) => return Err(err).context("Create wgpu surface for display"),
            Err(payload) => bail!(
                "Create wgpu surface panicked: {}",
                panic_payload_message(payload)
            ),
        };

        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .context("Surface reports no supported texture formats")?;
        let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            caps.alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Opaque)
        };

        let w = width.max(1);
        let h = height.max(1);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: Vec::new(),
            desired_maximum_frame_latency: 2,
        };
        configure_surface_checked(gpu, &surface, &config)?;

        let uniform_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("m7wall-uniforms"),
            size: std::mem::size_of::<WallpaperUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let arena_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("m7wall-arena-uniforms"),
            size: std::mem::size_of::<ArenaUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let shader_bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("m7wall-shader-bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let shader_bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("m7wall-shader-bg"),
            layout: &shader_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let ronin_bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("m7wall-ronin-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let ronin_bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("m7wall-ronin-bg"),
            layout: &ronin_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: arena_buf.as_entire_binding(),
                },
            ],
        });

        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("m7wall-video-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let video_bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("m7wall-video-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let (video_y_tex, video_u_tex, video_v_tex, video_bg) =
            create_video_textures_and_bg(&gpu.device, &video_bgl, &uniform_buf, &sampler, 16, 16);

        let vert_module = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("m7wall-fullscreen-vert"),
                source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(FULLSCREEN_VERTEX_WGSL)),
            });

        let shader_pipeline = build_shader_pipeline(
            &gpu.device,
            format,
            &ronin_bgl,
            &vert_module,
            wgpu::ShaderSource::Wgsl(Cow::Borrowed(SHADER_RONIN)),
        )?;
        let video_pipeline = build_video_pipeline(&gpu.device, format, &video_bgl, &vert_module);

        Ok(Self {
            display_id,
            width: w,
            height: h,
            surface,
            config,
            uniform_buf,
            arena_buf,
            shader_bgl,
            shader_bg,
            ronin_bgl,
            ronin_bg,
            video_bgl,
            video_bg,
            video_y_tex,
            video_u_tex,
            video_v_tex,
            video_tex_size: (16, 16),
            sampler,
            vert_module,
            shader_pipeline,
            video_pipeline,
            active_key: "builtin:ronin_storm".to_owned(),
            is_video: false,
            is_ronin: true,
            last_shader_error: None,
        })
    }

    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) -> Result<()> {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return Ok(());
        }
        self.width = w;
        self.height = h;
        self.config.width = w;
        self.config.height = h;
        configure_surface_checked(gpu, &self.surface, &self.config)
    }

    pub fn set_wallpaper(&mut self, gpu: &GpuContext, wallpaper: &Wallpaper) {
        if wallpaper.kind.video() {
            // Keep the previous shader/frame until the first decoded frame arrives,
            // so a slow video open never shows an uninitialized texture.
            self.active_key = format!("video:{}", wallpaper.id);
            self.last_shader_error = None;
            return;
        }
        let key = match wallpaper.kind {
            Kind::Builtin => format!(
                "builtin:{}",
                wallpaper.shader_id.as_deref().unwrap_or("ronin_storm")
            ),
            Kind::Wgsl | Kind::Glsl => format!(
                "file:{}:{}",
                wallpaper.id,
                wallpaper
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            ),
            _ => return,
        };
        if key == self.active_key && !self.is_video {
            return;
        }
        self.is_video = false;
        self.active_key = key;

        let next_is_ronin = wallpaper.kind == Kind::Builtin
            && wallpaper.shader_id.as_deref() == Some("ronin_storm");
        let bgl = if next_is_ronin {
            &self.ronin_bgl
        } else {
            &self.shader_bgl
        };
        match load_shader_pipeline(
            &gpu.device,
            self.config.format,
            bgl,
            &self.vert_module,
            wallpaper,
        ) {
            Ok(pipeline) => {
                self.shader_pipeline = pipeline;
                self.is_ronin = next_is_ronin;
                self.last_shader_error = None;
            }
            Err(err) => {
                let msg = format!("Shader '{}' failed: {err}", wallpaper.title);
                append_log("daemon.log", "ERROR", &msg);
                self.last_shader_error = Some(msg);
                // Keep the previous valid shader pipeline running instead of crashing.
            }
        }
    }

    pub fn upload_video_frame(&mut self, gpu: &GpuContext, w: u32, h: u32, yuv: &[u8]) {
        if w < 2 || h < 2 || (w & 1) != 0 || (h & 1) != 0 {
            return;
        }
        let uv_w = w / 2;
        let uv_h = h / 2;
        let Some(y_len) = (w as usize).checked_mul(h as usize) else {
            return;
        };
        let Some(uv_len) = (uv_w as usize).checked_mul(uv_h as usize) else {
            return;
        };
        let Some(u_end) = y_len.checked_add(uv_len) else {
            return;
        };
        let Some(total) = u_end.checked_add(uv_len) else {
            return;
        };
        if yuv.len() < total {
            return;
        }
        self.is_video = true;
        if self.video_tex_size != (w, h) {
            let (y_tex, u_tex, v_tex, bg) = create_video_textures_and_bg(
                &gpu.device,
                &self.video_bgl,
                &self.uniform_buf,
                &self.sampler,
                w,
                h,
            );
            self.video_y_tex = y_tex;
            self.video_u_tex = u_tex;
            self.video_v_tex = v_tex;
            self.video_bg = bg;
            self.video_tex_size = (w, h);
        }
        write_r8_plane(&gpu.queue, &self.video_y_tex, w, h, &yuv[..y_len]);
        write_r8_plane(
            &gpu.queue,
            &self.video_u_tex,
            uv_w,
            uv_h,
            &yuv[y_len..u_end],
        );
        write_r8_plane(
            &gpu.queue,
            &self.video_v_tex,
            uv_w,
            uv_h,
            &yuv[u_end..total],
        );
    }

    pub fn render(
        &mut self,
        gpu: &GpuContext,
        uniforms: &WallpaperUniforms,
        arena: Option<&ArenaUniforms>,
    ) -> Result<()> {
        gpu.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(uniforms));
        if self.is_ronin
            && let Some(data) = arena
        {
            gpu.queue
                .write_buffer(&self.arena_buf, 0, bytemuck::bytes_of(data));
        }

        let output = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                configure_surface_checked(gpu, &self.surface, &self.config)?;
                return Ok(());
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(err) => bail!("Acquire frame failed: {err}"),
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("m7wall-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("m7wall-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            if self.is_video {
                pass.set_pipeline(&self.video_pipeline);
                pass.set_bind_group(0, &self.video_bg, &[]);
            } else if self.is_ronin {
                pass.set_pipeline(&self.shader_pipeline);
                pass.set_bind_group(0, &self.ronin_bg, &[]);
            } else {
                pass.set_pipeline(&self.shader_pipeline);
                pass.set_bind_group(0, &self.shader_bg, &[]);
            }
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
        output.present();
        Ok(())
    }
}

fn create_r8_plane(device: &wgpu::Device, label: &str, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write_r8_plane(queue: &wgpu::Queue, tex: &wgpu::Texture, w: u32, h: u32, data: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

fn create_video_textures_and_bg(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::Texture, wgpu::Texture, wgpu::BindGroup) {
    let w = width.max(2) & !1;
    let h = height.max(2) & !1;
    let uv_w = w / 2;
    let uv_h = h / 2;
    let y_tex = create_r8_plane(device, "m7wall-video-y", w, h);
    let u_tex = create_r8_plane(device, "m7wall-video-u", uv_w, uv_h);
    let v_tex = create_r8_plane(device, "m7wall-video-v", uv_w, uv_h);
    let y_view = y_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let u_view = u_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let v_view = v_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("m7wall-video-bg"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&y_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&u_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&v_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    (y_tex, u_tex, v_tex, bg)
}

fn load_shader_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    bgl: &wgpu::BindGroupLayout,
    vert_module: &wgpu::ShaderModule,
    wallpaper: &Wallpaper,
) -> Result<wgpu::RenderPipeline> {
    match wallpaper.kind {
        Kind::Builtin => {
            let src = match wallpaper.shader_id.as_deref() {
                Some("void_singularity") => SHADER_VOID,
                Some("koi_eclipse") => SHADER_KOI,
                _ => SHADER_RONIN,
            };
            build_shader_pipeline(
                device,
                format,
                bgl,
                vert_module,
                wgpu::ShaderSource::Wgsl(Cow::Borrowed(src)),
            )
        }
        Kind::Wgsl => {
            let path = wallpaper.path.as_deref().context("Shader path missing")?;
            let src = read_shader_file(path)?;
            build_shader_pipeline(
                device,
                format,
                bgl,
                vert_module,
                wgpu::ShaderSource::Wgsl(Cow::Owned(src)),
            )
        }
        Kind::Glsl => {
            let path = wallpaper.path.as_deref().context("Shader path missing")?;
            let src = read_shader_file(path)?;
            build_shader_pipeline(
                device,
                format,
                bgl,
                vert_module,
                wgpu::ShaderSource::Glsl {
                    shader: Cow::Owned(src),
                    stage: wgpu::naga::ShaderStage::Fragment,
                    defines: Default::default(),
                },
            )
        }
        _ => bail!("Not a shader wallpaper"),
    }
}

fn read_shader_file(path: &Path) -> Result<String> {
    let meta = fs::metadata(path).with_context(|| format!("Stat {}", path.display()))?;
    if meta.len() > 2 * 1024 * 1024 {
        bail!("Shader exceeds 2 MB limit");
    }
    fs::read_to_string(path).with_context(|| format!("Read {}", path.display()))
}

fn build_shader_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    bgl: &wgpu::BindGroupLayout,
    vert_module: &wgpu::ShaderModule,
    source: wgpu::ShaderSource<'_>,
) -> Result<wgpu::RenderPipeline> {
    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let frag_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("m7wall-frag"),
        source,
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("m7wall-shader-layout"),
        bind_group_layouts: &[bgl],
        push_constant_ranges: &[],
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("m7wall-shader-pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: vert_module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &frag_module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    if let Some(err) = pollster::block_on(device.pop_error_scope()) {
        bail!("{err}");
    }
    Ok(pipeline)
}

fn build_video_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    bgl: &wgpu::BindGroupLayout,
    vert_module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let frag_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("m7wall-video-frag"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(VIDEO_WGSL)),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("m7wall-video-layout"),
        bind_group_layouts: &[bgl],
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("m7wall-video-pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: vert_module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &frag_module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}
