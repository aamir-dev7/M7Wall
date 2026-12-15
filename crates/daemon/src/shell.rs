use std::{
    ptr::null_mut,
    sync::atomic::{AtomicU32, Ordering},
};

use anyhow::{Context, Result, bail};
use m7wall_shared::Display;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PCWSTR, w},
};

pub const WAKE: u32 = WM_APP + 7;
pub const REFRESH: u32 = WM_APP + 9;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

const EVENTS_CLASS: PCWSTR = w!("M7WallEvents");
const SURFACE_CLASS: PCWSTR = w!("M7WallFrame");

unsafe extern "system" fn event_wnd(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(msg, WM_DISPLAYCHANGE | WM_SETTINGCHANGE)
        || (msg == WM_POWERBROADCAST && wparam.0 == PBT_APMRESUMEAUTOMATIC as usize)
        || msg == TASKBAR_CREATED.load(Ordering::Relaxed)
    {
        // SAFETY: This is a live message window.
        let _ = unsafe { PostMessageW(Some(hwnd), REFRESH, WPARAM(0), LPARAM(0)) };
    }
    // SAFETY: Forwards the original message data to Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn surface_wnd(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub struct Window(pub HWND);

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: The owning thread destroys this window.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

pub struct Events {
    pub window: Window,
}

impl Events {
    pub fn new() -> Result<Self> {
        // SAFETY: Registered classes and callbacks outlive these windows.
        unsafe {
            let module = GetModuleHandleW(None)?;
            let classes: [(PCWSTR, WNDPROC); 2] = [
                (EVENTS_CLASS, Some(event_wnd)),
                (SURFACE_CLASS, Some(surface_wnd)),
            ];
            for (name, proc) in classes {
                if RegisterClassW(&WNDCLASSW {
                    hInstance: module.into(),
                    lpfnWndProc: proc,
                    lpszClassName: name,
                    ..Default::default()
                }) == 0
                {
                    bail!(
                        "Register M7Wall window class: {}",
                        windows::core::Error::from_win32()
                    );
                }
            }
            TASKBAR_CREATED.store(
                RegisterWindowMessageW(w!("TaskbarCreated")),
                Ordering::Relaxed,
            );
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                EVENTS_CLASS,
                w!("M7Wall events"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module.into()),
                None,
            )?;
            Ok(Self {
                window: Window(hwnd),
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl From<&Display> for Bounds {
    fn from(d: &Display) -> Self {
        Self {
            x: d.x,
            y: d.y,
            width: d.width,
            height: d.height,
        }
    }
}

pub fn span(displays: &[Display]) -> Option<Bounds> {
    let x = displays.iter().map(|d| d.x).min()?;
    let y = displays.iter().map(|d| d.y).min()?;
    let right = displays.iter().map(|d| d.x + d.width as i32).max()?;
    let bottom = displays.iter().map(|d| d.y + d.height as i32).max()?;
    Some(Bounds {
        x,
        y,
        width: (right - x) as u32,
        height: (bottom - y) as u32,
    })
}

/// Where the wallpaper surface is parented inside the desktop.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DesktopSlot {
    /// Classic Explorer layout (Windows 10, Windows 11 up to 23H2):
    /// a top-level WorkerW behind the desktop icons.
    WorkerW(HWND),
    /// Raised desktop layout (Windows 11 24H2+, build 26200+):
    /// Progman hosts the icon layer, so the wallpaper becomes a Progman
    /// child slotted directly below SHELLDLL_DefView.
    Raised(HWND),
}

impl DesktopSlot {
    pub fn hwnd(self) -> HWND {
        match self {
            Self::WorkerW(hwnd) | Self::Raised(hwnd) => hwnd,
        }
    }
}

pub fn desktop_slot() -> Result<DesktopSlot> {
    unsafe extern "system" fn scan(window: HWND, param: LPARAM) -> BOOL {
        // SAFETY: EnumWindows calls back before result storage is dropped.
        unsafe {
            if FindWindowExW(Some(window), None, w!("SHELLDLL_DefView"), None).is_ok()
                && let Ok(worker) = FindWindowExW(None, Some(window), w!("WorkerW"), None)
            {
                *(param.0 as *mut HWND) = worker;
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    // SAFETY: These are Explorer class lookups.
    unsafe {
        let progman =
            FindWindowW(w!("Progman"), None).context("Windows Explorer desktop is unavailable")?;
        if let Ok(worker) = FindWindowExW(Some(progman), None, w!("WorkerW"), None) {
            return Ok(DesktopSlot::WorkerW(worker));
        }
        let mut found = HWND(null_mut());
        let _ = EnumWindows(Some(scan), LPARAM(&mut found as *mut HWND as isize));
        if !found.0.is_null() {
            return Ok(DesktopSlot::WorkerW(found));
        }
        // Raised desktop (Windows 11 24H2+): Progman carries the
        // redirection-free style and hosts the icon layer as a direct child.
        let style = GetWindowLongPtrW(progman, GWL_EXSTYLE);
        if style & WS_EX_NOREDIRECTIONBITMAP.0 as isize != 0
            && FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None).is_ok()
        {
            return Ok(DesktopSlot::Raised(progman));
        }
        bail!("Explorer has no compatible wallpaper layer")
    }
}

pub fn request_desktop(legacy: bool) {
    // SAFETY: These Explorer messages carry integer flags and require no reply.
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), None) {
            let (wparam, lparam) = if legacy { (0, 0) } else { (0xD, 1) };
            let _ = PostMessageW(Some(progman), 0x052C, WPARAM(wparam), LPARAM(lparam));
        }
    }
}

pub fn wallpaper_window(host: HWND, bounds: Bounds) -> Result<Window> {
    // SAFETY: The hidden host belongs to this daemon thread.
    unsafe {
        let module = GetModuleHandleW(None)?;
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            SURFACE_CLASS,
            w!("M7Wall wallpaper"),
            WS_CHILD | WS_DISABLED,
            0,
            0,
            bounds.width as i32,
            bounds.height as i32,
            Some(host),
            None,
            Some(module.into()),
            None,
        )?;
        Ok(Window(hwnd))
    }
}

pub fn attach(window: &Window, slot: DesktopSlot, bounds: Bounds) -> Result<()> {
    // SAFETY: The caller owns the child, and it stays hidden until ready.
    unsafe {
        let parent = slot.hwnd();
        let mut origin = POINT::default();
        if !ClientToScreen(parent, &mut origin).as_bool() {
            bail!("Explorer wallpaper layer disappeared");
        }
        SetParent(window.0, Some(parent)).context("Attach wallpaper to Explorer")?;
        let x = bounds.x - origin.x;
        let y = bounds.y - origin.y;
        match slot {
            DesktopSlot::WorkerW(_) => {
                SetWindowPos(
                    window.0,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                )?;
            }
            DesktopSlot::Raised(_) => {
                // Slot directly below the icon layer so the wallpaper sits
                // behind SHELLDLL_DefView without covering the icons.
                let icons = FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), None)
                    .context("Desktop icon layer is unavailable")?;
                SetWindowPos(
                    window.0,
                    Some(icons),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                )?;
            }
        }
    }
    Ok(())
}
