use std::{mem::size_of, path::Path};

use serde::{Deserialize, Serialize};
use windows::{
    Win32::{
        Foundation::{LPARAM, RECT, WIN32_ERROR},
        Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW},
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
        UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
            SetProcessDpiAwarenessContext,
        },
    },
    core::{BOOL, w},
};

const RUN_KEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP_NAME: windows::core::PCWSTR = w!("M7Wallpaper");
const LEGACY_APP_NAME: windows::core::PCWSTR = w!("M7Wall");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Display {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub primary: bool,
}

impl Display {
    pub fn label(&self) -> &str {
        self.id.rsplit('\\').next().unwrap_or(&self.id)
    }
}

pub fn dpi_awareness() {
    // SAFETY: Set DPI awareness before this process creates windows.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: EnumDisplayMonitors calls back with a live monitor and output vector.
        if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
            let (mut dx, mut dy) = (96, 96);
            let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            let bounds = info.monitorInfo.rcMonitor;
            let name: Vec<_> = info
                .szDevice
                .into_iter()
                .take_while(|ch| *ch != 0)
                .collect();
            unsafe { &mut *(data.0 as *mut Vec<Display>) }.push(Display {
                id: String::from_utf16_lossy(&name),
                x: bounds.left,
                y: bounds.top,
                width: (bounds.right - bounds.left) as u32,
                height: (bounds.bottom - bounds.top) as u32,
                dpi: dx,
                primary: info.monitorInfo.dwFlags & 1 != 0,
            });
        }
        BOOL(1)
    }
    let mut displays = Vec::<Display>::new();
    // SAFETY: The callback ends before its output vector is dropped.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut displays as *mut _ as isize),
        )
    };
    displays.sort_by_key(|display| (!display.primary, display.x, display.y));
    displays
}

pub fn startup_enabled() -> bool {
    [APP_NAME, LEGACY_APP_NAME].into_iter().any(|name| {
        let mut bytes = 0;
        // SAFETY: This query only asks for the registry value size.
        (unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                name,
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut bytes),
            )
        }) == WIN32_ERROR(0)
    })
}

pub fn set_startup(exe: Option<&Path>) -> anyhow::Result<()> {
    if let Some(exe) = exe {
        let command = format!("\"{}\"", exe.display());
        let bytes: Vec<u8> = command
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        // SAFETY: The null-terminated UTF-16 buffer stays live for the call.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                APP_NAME,
                REG_SZ.0,
                Some(bytes.as_ptr().cast()),
                bytes.len() as u32,
            )
        }
        .ok()?;
        delete_startup_value(LEGACY_APP_NAME)?;
    } else {
        delete_startup_value(APP_NAME)?;
        delete_startup_value(LEGACY_APP_NAME)?;
    }
    Ok(())
}

fn delete_startup_value(name: windows::core::PCWSTR) -> anyhow::Result<()> {
    // SAFETY: Deletes only the named startup value.
    let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, name) };
    if result != WIN32_ERROR(2) {
        result.ok()?;
    }
    Ok(())
}
