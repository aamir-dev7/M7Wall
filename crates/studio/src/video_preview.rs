use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    slice,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use anyhow::{Context as _, Result};
use eframe::egui::{
    ColorImage, Context, CornerRadius, Image, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use windows::Win32::{
    Foundation::{HMODULE, RECT},
    Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::Common::*},
    Media::MediaFoundation::*,
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
    UI::Shell::UrlCreateFromPathW,
};
use windows_core::{BSTR, Interface, PCWSTR, PWSTR, implement};

const PREVIEW_WIDTH: u32 = 320;
const PREVIEW_HEIGHT: u32 = 180;

struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

pub struct VideoPreview {
    frames: Receiver<Frame>,
    stop: Arc<AtomicBool>,
    texture: Option<TextureHandle>,
}

impl VideoPreview {
    pub fn new(
        path: std::path::PathBuf,
        size: [u32; 2],
        display: Option<[u32; 2]>,
        ctx: Context,
    ) -> (Self, JoinHandle<()>) {
        let (send, frames) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let worker = thread::spawn(move || {
            let Ok(_runtime) = MediaRuntime::start() else {
                return;
            };
            if let Some((cache, _, _)) =
                display.and_then(|d| m7wall_shared::playback_cache::proxy_path(&path, size, d))
                && cache.is_file()
            {
                let _ = run_preview(&cache, size, &send, &worker_stop, &ctx);
            }
            if !worker_stop.load(Ordering::Acquire) {
                let _ = run_preview(&path, size, &send, &worker_stop, &ctx);
            }
        });
        (
            Self {
                frames,
                stop,
                texture: None,
            },
            worker,
        )
    }

    pub fn paint(&mut self, ui: &Ui, rect: Rect, radius: CornerRadius) -> bool {
        while let Ok(frame) = self.frames.try_recv() {
            let image = ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.rgba,
            );
            if let Some(texture) = &mut self.texture {
                texture.set(image, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "m7wall-live-video-preview",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
        }
        let Some(texture) = &self.texture else {
            return false;
        };
        let factor =
            (rect.width() / rect.height()) / (PREVIEW_WIDTH as f32 / PREVIEW_HEIGHT as f32);
        let uv = Rect::from_center_size(
            pos2(0.5, 0.5),
            vec2(factor.min(1.0), factor.recip().min(1.0)),
        );
        Image::from_texture(texture)
            .uv(uv)
            .corner_radius(radius)
            .paint_at(ui, rect);
        true
    }
}

impl Drop for VideoPreview {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn run_preview(
    path: &Path,
    size: [u32; 2],
    output: &SyncSender<Frame>,
    stop: &AtomicBool,
    ctx: &Context,
) -> Result<()> {
    let source = Source::new(path, size)?;
    let (target, staging) = textures(&source)?;
    while !stop.load(Ordering::Acquire) {
        if source.tick()? {
            let rgba = copy_frame(&source, &target, &staging)?;
            if output
                .try_send(Frame {
                    width: PREVIEW_WIDTH,
                    height: PREVIEW_HEIGHT,
                    rgba,
                })
                .is_ok()
            {
                ctx.request_repaint();
            }
        }
        thread::sleep(Duration::from_millis(32));
    }
    Ok(())
}

struct MediaRuntime;

impl MediaRuntime {
    fn start() -> Result<Self> {
        // SAFETY: This worker owns COM and calls Media Foundation on its thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .context("Initialize preview COM")?;
            if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(error.into());
            }
        }
        Ok(Self)
    }
}

impl Drop for MediaRuntime {
    fn drop(&mut self) {
        // SAFETY: Media Foundation objects drop before this worker guard.
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

#[implement(IMFMediaEngineNotify)]
struct Notify(Arc<AtomicU32>);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _: usize, error: u32) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.0.store(error.max(1), Ordering::Release);
        }
        Ok(())
    }
}

struct Source {
    engine: IMFMediaEngine,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    error: Arc<AtomicU32>,
    source_rect: MFVideoNormalizedRect,
}

impl Source {
    fn new(path: &Path, size: [u32; 2]) -> Result<Self> {
        // SAFETY: COM/MF are active and output pointers stay live for the calls.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .context("Create preview Direct3D device")?;
            let device = device.context("Preview Direct3D device is unavailable")?;
            let context = context.context("Preview Direct3D context is unavailable")?;
            let lock: ID3D11Multithread = device.cast()?;
            let _ = lock.SetMultithreadProtected(true);
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("Create preview DXGI manager")?;
            manager.ResetDevice(&device, token)?;
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 4)?;
            let attributes = attributes.context("Create preview media attributes")?;
            let error = Arc::new(AtomicU32::new(0));
            let notify: IMFMediaEngineNotify = Notify(error.clone()).into();
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?;
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
            let mut url = vec![0; wide.len() * 4 + 16];
            let mut length = url.len() as u32;
            UrlCreateFromPathW(
                PCWSTR(wide.as_ptr()),
                PWSTR(url.as_mut_ptr()),
                &mut length,
                0,
            )?;
            let end = url.iter().position(|unit| *unit == 0).unwrap_or(url.len());
            let source = BSTR::from_wide(&url[..end]);
            engine.SetMuted(true)?;
            engine.SetLoop(true)?;
            engine.SetSource(&source)?;
            engine.Play()?;
            let [width, height] = size.map(|value| value.max(1));
            let ratio =
                (PREVIEW_WIDTH as f32 / PREVIEW_HEIGHT as f32) / (width as f32 / height as f32);
            let mut source_rect = MFVideoNormalizedRect {
                left: 0.0,
                top: 0.0,
                right: 1.0,
                bottom: 1.0,
            };
            source_rect.left = (1.0 - ratio.min(1.0)) * 0.5;
            source_rect.right = 1.0 - source_rect.left;
            source_rect.top = (1.0 - ratio.recip().min(1.0)) * 0.5;
            source_rect.bottom = 1.0 - source_rect.top;
            Ok(Self {
                engine,
                device,
                context,
                error,
                source_rect,
            })
        }
    }

    fn tick(&self) -> Result<bool> {
        let code = self.error.load(Ordering::Acquire);
        if code != 0 {
            anyhow::bail!("Media Foundation preview failed (0x{code:08X})");
        }
        let mut timestamp = 0;
        // SAFETY: The engine is live; S_FALSE means there is no new frame.
        let result = unsafe {
            (Interface::vtable(&self.engine).OnVideoStreamTick)(
                Interface::as_raw(&self.engine),
                &mut timestamp,
            )
        };
        result.ok()?;
        Ok(result.0 == 0)
    }

    fn transfer(&self, texture: &ID3D11Texture2D) -> Result<()> {
        let destination = RECT {
            left: 0,
            top: 0,
            right: PREVIEW_WIDTH as i32,
            bottom: PREVIEW_HEIGHT as i32,
        };
        // SAFETY: Rectangles match the live preview texture bounds.
        unsafe {
            self.engine.TransferVideoFrame(
                texture,
                Some(&self.source_rect),
                &destination,
                Some(&MFARGB {
                    rgbAlpha: 255,
                    ..Default::default()
                }),
            )?;
        }
        Ok(())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        // SAFETY: This is the last owner; no engine calls follow Shutdown.
        let _ = unsafe { self.engine.Shutdown() };
    }
}

fn textures(source: &Source) -> Result<(ID3D11Texture2D, ID3D11Texture2D)> {
    let mut desc = D3D11_TEXTURE2D_DESC {
        Width: PREVIEW_WIDTH,
        Height: PREVIEW_HEIGHT,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        ..Default::default()
    };
    // SAFETY: Both bounded textures stay on the worker thread.
    unsafe {
        let mut target = None;
        source
            .device
            .CreateTexture2D(&desc, None, Some(&mut target))?;
        let target = target.context("Preview render texture is unavailable")?;
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut staging = None;
        source
            .device
            .CreateTexture2D(&desc, None, Some(&mut staging))?;
        Ok((
            target,
            staging.context("Preview readback texture is unavailable")?,
        ))
    }
}

fn copy_frame(
    source: &Source,
    target: &ID3D11Texture2D,
    staging: &ID3D11Texture2D,
) -> Result<Vec<u8>> {
    source.transfer(target)?;
    // SAFETY: The read-only staging texture is unmapped after the row copy.
    unsafe {
        source.context.CopyResource(staging, target);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        source
            .context
            .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let data = slice::from_raw_parts(
            mapped.pData.cast::<u8>(),
            mapped.RowPitch as usize * PREVIEW_HEIGHT as usize,
        );
        let mut rgba = Vec::with_capacity((PREVIEW_WIDTH * PREVIEW_HEIGHT * 4) as usize);
        for row in data.chunks_exact(mapped.RowPitch as usize) {
            for bgra in row[..(PREVIEW_WIDTH * 4) as usize].as_chunks::<4>().0 {
                rgba.extend_from_slice(&[bgra[2], bgra[1], bgra[0], 255]);
            }
        }
        source.context.Unmap(staging, 0);
        Ok(rgba)
    }
}
