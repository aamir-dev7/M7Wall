//! Runtime frame-rate governor.
//!
//! Watches GPU load and present cost, steps wallpaper playback down under
//! pressure and back up when the machine is idle, and detects the
//! fullscreen-app and battery states that temporarily hold the wallpaper.

use std::time::{Duration, Instant};

use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow},
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    UI::WindowsAndMessaging::{
        GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, WS_CAPTION,
    },
};

/// Never step below 5 FPS at a 30 FPS base.
const FLOOR: f32 = 1.0 / 6.0;

#[derive(Default)]
pub struct Governor {
    /// Multiplier applied to the configured FPS; 1.0 is the full rate.
    scale: f32,
    #[allow(clippy::option_option)]
    last_adjust: Option<Instant>,
    /// True while a fullscreen app is holding the wallpaper.
    pub fullscreen: bool,
    /// True while battery state is holding the wallpaper.
    pub battery: bool,
}

impl Governor {
    pub fn new() -> Self {
        Self {
            scale: 1.0,
            last_adjust: Some(Instant::now()),
            fullscreen: false,
            battery: false,
        }
    }

    /// Multiply the configured FPS by this to get the current target.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Watch GPU load and present cost; step the frame rate down under
    /// pressure and back up when the machine is idle.
    pub fn feed(&mut self, gpu_busy: Option<f64>, frame_cost: Duration, frame_period: Duration) {
        let Some(last) = self.last_adjust else {
            self.last_adjust = Some(Instant::now());
            return;
        };
        if last.elapsed() < Duration::from_secs(2) {
            return;
        }
        let stressed = gpu_busy.is_some_and(|gpu| gpu > 85.0) || frame_cost > frame_period * 2;
        let idle = gpu_busy.is_none_or(|gpu| gpu < 45.0) && frame_cost < frame_period * 3 / 2;
        if stressed && self.scale > FLOOR {
            self.scale = (self.scale / 2.0).max(FLOOR);
            self.last_adjust = Some(Instant::now());
        } else if idle && self.scale < 1.0 && last.elapsed() >= Duration::from_secs(5) {
            self.scale = (self.scale * 2.0).min(1.0);
            self.last_adjust = Some(Instant::now());
        }
    }

    /// Update and report the hold state (fullscreen app / battery saver).
    pub fn should_hold(&mut self, pause_fullscreen: bool, pause_battery: bool) -> bool {
        self.fullscreen = pause_fullscreen && fullscreen_app_running();
        self.battery = pause_battery && battery_saver_on();
        self.fullscreen || self.battery
    }
}

fn fullscreen_app_running() -> bool {
    // SAFETY: Read-only queries about the foreground window and its monitor.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(foreground, &mut rect).is_err() {
            return false;
        }
        let bounds = info.monitorInfo.rcMonitor;
        let covers = rect.left == bounds.left
            && rect.top == bounds.top
            && rect.right == bounds.right
            && rect.bottom == bounds.bottom;
        // A borderless window that covers the monitor is a fullscreen app.
        let style = GetWindowLongPtrW(foreground, GWL_STYLE);
        covers && (style & WS_CAPTION.0 as isize) != WS_CAPTION.0 as isize
    }
}

fn battery_saver_on() -> bool {
    // SAFETY: Fills a caller-owned status record.
    unsafe {
        let mut status = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut status).is_err() {
            return false;
        }
        // ACLineStatus 0 = on battery; BatteryFlag bit 8 = battery saver.
        status.ACLineStatus == 0 || status.BatteryFlag & 8 != 0
    }
}
