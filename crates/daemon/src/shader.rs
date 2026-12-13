use std::{
    borrow::Cow,
    fs,
    num::NonZeroIsize,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use m7wall_shared::{
    Config, Kind, Scaling, Wallpaper,
    shaders::{VERTEX, uniforms},
};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use wgpu::*;
use windows::Win32::{
    Foundation::{HWND, POINT},
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
        WindowsAndMessaging::GetCursorPos,
    },
};

use crate::shell::Bounds;

enum Code {
    Wgsl(String),
    SpirV(Vec<u32>),
}

impl Code {
    fn read(item: &Wallpaper) -> Result<Self> {
        let path = item
            .path
            .as_deref()
            .context("Wallpaper source file is unavailable")?;
        if fs::metadata(path)?.len() > 512 * 1024 {
            bail!("Shader files must be 512 KB or smaller.");
        }
        if item.kind == Kind::Wgsl {
            return Ok(Self::Wgsl(fs::read_to_string(path)?));
        }
        compile_hlsl(path).map(Self::SpirV)
    }

    fn source(&self) -> ShaderSource<'_> {
        match self {
            Self::Wgsl(code) => ShaderSource::Wgsl(Cow::Borrowed(code)),
            Self::SpirV(code) => ShaderSource::SpirV(Cow::Borrowed(code)),
        }
    }
}

fn compile_hlsl(path: &Path) -> Result<Vec<u32>> {
    let compiler = std::env::var_os("M7WALL_DXC")
        .map(PathBuf::from)
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let compiler = exe.parent()?.join("tools/dxc/dxc.exe");
            compiler.is_file().then_some(compiler)
        })
        .or_else(|| {
            let compiler = PathBuf::from(std::env::var_os("VULKAN_SDK")?).join("Bin/dxc.exe");
            compiler.is_file().then_some(compiler)
        })
        .or_else(|| {
            std::env::var_os("PATH").and_then(|paths| {
                std::env::split_paths(&paths)
                    .map(|p| p.join("dxc.exe"))
                    .find(|p| p.is_file())
            })
        })
        .or_else(|| {
            let root =
                PathBuf::from(std::env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
            let mut versions: Vec<_> = fs::read_dir(root)
                .ok()?
                .filter_map(|entry| entry.ok().map(|e| e.path().join("x64/dxc.exe")))
                .collect();
            versions.sort();
            versions.into_iter().rev().find(|path| path.is_file())
        })
        .context("HLSL needs a SPIR-V-enabled dxc.exe. Set M7WALL_DXC to its path.")?;
    let temp = tempfile::tempdir()?;
    let output = temp.path().join("fragment.spv");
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
        .output()?;
    if !result.status.success() {
        bail!("{}", String::from_utf8_lossy(&result.stderr).trim());
    }
    Ok(fs::read(output)?
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_le_bytes)
        .collect())
}

pub(crate) struct Gpu {
    _instance: Instance,
    pub(crate) adapter: Adapter,
    pub(crate) device: Device,
    pub(crate) queue: Queue,
}

impl Gpu {
    pub(crate) fn instance() -> Instance {
        let mut desc = InstanceDescriptor::new_without_display_handle();
        desc.backends = Backends::DX12;
        Instance::new(desc)
    }

    pub(crate) fn new(instance: Instance, surface: Option<&Surface<'_>>) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::LowPower,
            compatible_surface: surface,
            ..Default::default()
        }))
        .context("No Direct3D 12 adapter found")?;
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            memory_hints: MemoryHints::Manual {
                suballocated_device_memory_block_size: 4 * 1024 * 1024..16 * 1024 * 1024,
            },
            ..Default::default()
        }))?;
        Ok(Self {
            _instance: instance,
            adapter,
            device,
            queue,
        })
    }
}

pub struct Shader {
    pipeline: RenderPipeline,
    uniforms: Buffer,
    group: BindGroup,
}

impl Shader {
    fn new(gpu: &Gpu, item: &Wallpaper, format: TextureFormat) -> Result<Self> {
        let code = Code::read(item)?;
        let d = &gpu.device;
        let errors = d.push_error_scope(ErrorFilter::Validation);
        let vertex = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Fullscreen triangle"),
            source: ShaderSource::Wgsl(VERTEX.into()),
        });
        let fragment = d.create_shader_module(ShaderModuleDescriptor {
            label: Some(&item.title),
            source: code.source(),
        });
        let uniforms = d.create_buffer(&BufferDescriptor {
            label: Some("Wallpaper uniforms"),
            size: 80,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(80),
                },
                count: None,
            }],
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(&item.title),
            layout: Some(&pipeline_layout),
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
                targets: &[Some(format.into())],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        if let Some(error) = pollster::block_on(errors.pop()) {
            bail!("{}: {error}", item.title);
        }
        Ok(Self {
            pipeline,
            uniforms,
            group,
        })
    }

    fn draw(&self, gpu: &Gpu, target: &Texture, data: [f32; 20], encoder: &mut CommandEncoder) {
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&data));
        let view = target.create_view(&TextureViewDescriptor::default());
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub struct DesktopShader {
    surface: Surface<'static>,
    surface_config: SurfaceConfiguration,
    shader: Shader,
    gpu: Gpu,
    started: Instant,
    source_aspect: f32,
    origin: [i32; 2],
}

impl DesktopShader {
    pub fn new(hwnd: HWND, bounds: Bounds, item: &Wallpaper) -> Result<Self> {
        let hwnd = NonZeroIsize::new(hwnd.0 as isize).context("Missing desktop window")?;
        let instance = Gpu::instance();
        // SAFETY: The window and renderer outlive this surface.
        let surface = unsafe {
            instance.create_surface_unsafe(SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())),
                raw_window_handle: RawWindowHandle::Win32(Win32WindowHandle::new(hwnd)),
            })
        }?;
        let gpu = Gpu::new(instance, Some(&surface))?;
        let mut surface_config = surface
            .get_default_config(&gpu.adapter, bounds.width, bounds.height)
            .context("Wallpaper surface is incompatible with this GPU")?;
        surface_config.desired_maximum_frame_latency = 1;
        surface.configure(&gpu.device, &surface_config);
        let shader = Shader::new(&gpu, item, surface_config.format)?;
        Ok(Self {
            surface,
            surface_config,
            shader,
            gpu,
            started: Instant::now(),
            source_aspect: item.width as f32 / item.height.max(1) as f32,
            origin: [bounds.x, bounds.y],
        })
    }

    pub fn draw(&self, config: &Config, audio: [f32; 4]) -> Result<()> {
        use CurrentSurfaceTexture::*;
        let frame = match self.surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => frame,
            Timeout | Occluded => return Ok(()),
            Outdated | Lost => {
                self.surface
                    .configure(&self.gpu.device, &self.surface_config);
                return Ok(());
            }
            Validation => bail!("The desktop graphics surface failed validation"),
        };
        let (w, h) = (self.surface_config.width, self.surface_config.height);
        let mouse = cursor_uniform(self.origin, [w, h]);
        let data = uniforms(
            [w, h],
            self.started.elapsed().as_secs_f32() * config.shader_speed,
            config.shader_color,
            audio,
            mouse,
            config.scaling,
            self.source_aspect,
        );
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.shader
            .draw(&self.gpu, &frame.texture, data, &mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
        Ok(())
    }
}

fn cursor_uniform(origin: [i32; 2], dimensions: [u32; 2]) -> [f32; 4] {
    let mut point = POINT::default();
    // SAFETY: The pointer is a valid writable Win32 point.
    if unsafe { GetCursorPos(&mut point) }.is_err() {
        return [0.0; 4];
    }
    let [width, height] = dimensions;
    let x = point.x - origin[0];
    let y = point.y - origin[1];
    let inside = x >= 0 && y >= 0 && x < width as i32 && y < height as i32;
    [
        x as f32 / width.max(1) as f32,
        y as f32 / height.max(1) as f32,
        // SAFETY: This query only reads the left mouse-button state.
        (unsafe { GetAsyncKeyState(VK_LBUTTON.0.into()) } as u16 & 0x8000 != 0) as u8 as f32,
        inside as u8 as f32,
    ]
}

pub fn thumbnail(item: &Wallpaper, path: &Path) -> Result<()> {
    const W: u32 = 640;
    const H: u32 = 360;
    let gpu = Gpu::new(Gpu::instance(), None)?;
    let format = TextureFormat::Rgba8Unorm;
    let shader = Shader::new(&gpu, item, format)?;
    let size = Extent3d {
        width: W,
        height: H,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let buffer = gpu.device.create_buffer(&BufferDescriptor {
        label: None,
        size: (W * H * 4) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    shader.draw(
        &gpu,
        &texture,
        uniforms(
            [W, H],
            0.65,
            [255; 3],
            [0.0; 4],
            [0.0; 4],
            Scaling::Fill,
            16.0 / 9.0,
        ),
        &mut encoder,
    );
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(W * 4),
                rows_per_image: Some(H),
            },
        },
        size,
    );
    let index = gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = mpsc::channel();
    buffer.slice(..).map_async(MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    gpu.device.poll(PollType::Wait {
        submission_index: index,
        timeout: Some(Duration::from_secs(5)),
    })?;
    rx.recv_timeout(Duration::from_secs(2))??;
    let pixels = buffer.slice(..).get_mapped_range()?;
    save_png(path, W, H, &pixels)
}

pub fn save_png(path: &Path, width: u32, height: u32, pixels: &[u8]) -> Result<()> {
    let file = fs::File::create(path)?;
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(pixels)?;
    Ok(())
}
