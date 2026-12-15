use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use interprocess::local_socket::{
    GenericNamespaced, ListenerOptions, Stream, ToNsName, prelude::*,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

mod desktop;
pub use desktop::{Display, displays, dpi_awareness, set_startup, startup_enabled};
pub mod playback_cache;
pub mod shaders;

pub const PIPE_NAME: &str = "m7wall_ipc";
pub const ALL_DISPLAYS: &str = "";
pub const RESUME_MESSAGE: &str = "Wallpaper playing";
const MAX_MESSAGE: u64 = 2 * 1024 * 1024;
const REMOVED_STARTER_WALLPAPERS: [&str; 8] = [
    "cyber_grid",
    "aurora_borealis",
    "rain_on_glass",
    "synthwave_drive",
    "starfield",
    "pixel-cat-neighbourhood",
    "painted-little-things",
    "windowlight",
];

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Fps {
    #[default]
    Auto,
    Thirty,
    Sixty,
}

impl Fps {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Thirty, Self::Sixty];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Thirty => "30 FPS",
            Self::Sixty => "60 FPS",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Scaling {
    #[default]
    Fill,
    Fit,
    Stretch,
    Span,
}

impl Scaling {
    pub const ALL: [Self; 4] = [Self::Fill, Self::Fit, Self::Stretch, Self::Span];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fill => "Fill",
            Self::Fit => "Fit",
            Self::Stretch => "Stretch",
            Self::Span => "Span",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Kind {
    Builtin,
    Wgsl,
    Hlsl,
    Mp4,
    Webm,
    Mkv,
}

impl Kind {
    pub fn from_path(path: &Path) -> Result<Self> {
        Ok(
            match path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "wgsl" => Self::Wgsl,
                "hlsl" => Self::Hlsl,
                "mp4" => Self::Mp4,
                "webm" => Self::Webm,
                "mkv" => Self::Mkv,
                _ => bail!("Choose an MP4, WebM, MKV, WGSL, or HLSL file."),
            },
        )
    }

    pub fn shader(self) -> bool {
        matches!(self, Self::Wgsl | Self::Hlsl)
    }

    pub fn video(self) -> bool {
        matches!(self, Self::Mp4 | Self::Webm | Self::Mkv)
    }

    pub fn builtin(self) -> bool {
        matches!(self, Self::Builtin)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Builtin => "Built-in",
            Self::Wgsl => "WGSL",
            Self::Hlsl => "HLSL",
            Self::Mp4 => "MP4",
            Self::Webm => "WebM",
            Self::Mkv => "MKV",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Wallpaper {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub path: Option<PathBuf>,
    pub favorite: bool,
    pub width: u32,
    pub height: u32,
    pub fps: Option<f32>,
    pub thumbnail: Option<PathBuf>,
}

impl Wallpaper {
    pub fn resolution(&self) -> String {
        format!("{} × {}", self.width, self.height)
    }

    pub fn frame_rate(&self) -> String {
        self.fps
            .map_or_else(|| "Auto".into(), |fps| format!("{fps:.0} FPS"))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub library: Vec<Wallpaper>,
    pub current: String,
    pub assignments: BTreeMap<String, String>,
    pub paused: bool,
    pub muted: bool,
    pub volume: u8,
    pub fps: Fps,
    pub scaling: Scaling,
    pub audio_reactive: bool,
    pub audio_gain: f32,
    pub shader_speed: f32,
    pub shader_color: [u8; 3],
    pub hotkey: bool,
    /// Hold the wallpaper while a fullscreen app is in the foreground.
    pub pause_fullscreen: bool,
    /// Hold the wallpaper while the device runs on battery.
    pub pause_battery: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            library: Vec::new(),
            current: String::new(),
            assignments: BTreeMap::new(),
            paused: false,
            muted: false,
            volume: 80,
            fps: Fps::Auto,
            scaling: Scaling::Fill,
            audio_reactive: false,
            audio_gain: 1.0,
            shader_speed: 1.0,
            shader_color: [255; 3],
            hotkey: true,
            pause_fullscreen: true,
            pause_battery: false,
        }
    }
}

impl Config {
    pub fn wallpaper(&self, id: &str) -> Option<&Wallpaper> {
        self.library.iter().find(|item| item.id == id)
    }

    pub fn assigned(&self, monitor: &str) -> &str {
        if self.scaling != Scaling::Span {
            return self
                .assignments
                .get(monitor)
                .map_or(&self.current, String::as_str);
        }
        &self.current
    }

    pub fn has_selection(&self, displays: &[Display]) -> bool {
        displays.iter().any(|d| !self.assigned(&d.id).is_empty())
    }

    pub fn next(&self) -> Option<String> {
        if self.library.is_empty() {
            return None;
        }
        let index = self.library.iter().position(|item| item.id == self.current);
        Some(
            self.library[index.map_or(0, |i| (i + 1) % self.library.len())]
                .id
                .clone(),
        )
    }

    pub fn load() -> Result<Self> {
        let path = config_dir()?.join("config.json");
        let mut config = match File::open(&path) {
            Ok(file) => match serde_json::from_reader(file) {
                Ok(config) => config,
                Err(_) => {
                    // A damaged settings file must never keep the daemon from
                    // starting; back it up and continue with defaults.
                    let _ = fs::copy(&path, path.with_extension("json.corrupt"));
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error).with_context(|| format!("Open {}", path.display())),
        };
        let changed = config.remove_starter_wallpapers();
        if changed {
            config.save()?;
        }
        Ok(config)
    }

    fn remove_starter_wallpapers(&mut self) -> bool {
        let old_len = self.library.len();
        let old_current = self.current.clone();
        let old_assignments = self.assignments.len();
        self.library.retain(|item| {
            !(item.path.is_none() && REMOVED_STARTER_WALLPAPERS.contains(&item.id.as_str()))
        });
        self.assignments
            .retain(|_, id| self.library.iter().any(|item| item.id == *id));
        if !self.current.is_empty()
            && !self.library.iter().any(|item| item.id == self.current)
            && REMOVED_STARTER_WALLPAPERS.contains(&self.current.as_str())
        {
            self.current.clear();
        }
        old_len != self.library.len()
            || old_current != self.current
            || old_assignments != self.assignments.len()
    }

    pub fn save(&self) -> Result<()> {
        let directory = config_dir()?;
        fs::create_dir_all(&directory)?;
        let mut file = tempfile::NamedTempFile::new_in(&directory)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(directory.join("config.json"))?;
        Ok(())
    }
}

pub fn config_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("M7WALL_CONFIG_DIR") {
        return Ok(path.into());
    }
    Ok(
        PathBuf::from(std::env::var_os("APPDATA").context("APPDATA is unavailable")?)
            .join("M7Wall"),
    )
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Telemetry {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub vram_mb: Option<f64>,
    pub ram_mb: Option<f64>,
    pub audio: [f32; 4],
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Snapshot {
    pub config: Config,
    pub displays: Vec<Display>,
    pub telemetry: Telemetry,
    pub startup: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Command {
    Status,
    Apply { id: String, display: String },
    Import(Vec<PathBuf>),
    Rename { id: String, title: String },
    Favorite(String),
    Remove(String),
    Pause(bool),
    Next,
    SetVolume(u8),
    SetMuted(bool),
    SetFps(Fps),
    SetScaling(Scaling),
    SetAudio(bool),
    SetAudioGain(f32),
    SetShaderSpeed(f32),
    SetShaderColor([u8; 3]),
    SetStartup(bool),
    SetHotkey(bool),
    SetFullscreenPause(bool),
    SetBatteryPause(bool),
    ClearAssignment(String),
    Exit,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Reply {
    pub snapshot: Snapshot,
    pub message: Option<String>,
    pub error: Option<String>,
}

fn pipe_name() -> String {
    std::env::var("M7WALL_PIPE_NAME").unwrap_or_else(|_| PIPE_NAME.to_string())
}

pub fn listen() -> Result<interprocess::local_socket::Listener> {
    Ok(ListenerOptions::new()
        .name(pipe_name().to_ns_name::<GenericNamespaced>()?)
        .create_sync()?)
}

pub fn send(command: &Command) -> Result<Reply> {
    let stream = Stream::connect(pipe_name().to_ns_name::<GenericNamespaced>()?)?;
    write_message(&stream, command)?;
    read_message(&stream)
}

pub fn read_message<T: DeserializeOwned>(stream: &Stream) -> Result<T> {
    let mut line = Vec::new();
    BufReader::new(stream.take(MAX_MESSAGE)).read_until(b'\n', &mut line)?;
    if line.last() != Some(&b'\n') {
        bail!("Incomplete or oversized IPC message");
    }
    Ok(serde_json::from_slice(&line)?)
}

pub fn write_message<T: Serialize>(mut stream: &Stream, message: &T) -> Result<()> {
    let mut data = serde_json::to_vec(message)?;
    if data.len() as u64 >= MAX_MESSAGE {
        bail!("IPC message exceeds the size limit");
    }
    data.push(b'\n');
    stream.write_all(&data)?;
    Ok(())
}
