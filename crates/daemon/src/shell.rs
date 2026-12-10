use std::{
    mem::size_of,
    ptr::null_mut,
    sync::atomic::{AtomicIsize, AtomicU32, Ordering},
};

use anyhow::{Context, Result, bail};
use m7wall_shared::{Config, Display};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
            Gdi::{
                ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                MonitorFromWindow,
            },
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Shell::{
                QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
                SHQueryUserNotificationState,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PCWSTR, PWSTR, w},
};

pub const WAKE: u32 = WM_APP + 7;
pub const FOCUS: u32 = WM_APP + 8;
pub const REFRESH: u32 = WM_APP + 9;
static FOREGROUND_CHANNEL: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

const EVENTS_CLASS: PCWSTR = w!("M7WallEvents");
const SURFACE_CLASS: PCWSTR = w!("M7WallFrame");

unsafe extern "system" fn event_wnd(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(msg, WM_POWERBROADCAST | WM_DISPLAYCHANGE | WM_SETTINGCHANGE)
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

unsafe extern "system" fn foreground_event(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_OBJECT_LOCATIONCHANGE {
        // SAFETY: This callback only reads the foreground window.
        let focused = unsafe { GetForegroundWindow() };
        if object != OBJID_WINDOW.0 || child != 0 || window != focused {
            return;
        }
    }
    let hwnd = FOREGROUND_CHANNEL.load(Ordering::Relaxed);
    if hwnd != 0 {
        // SAFETY: The hook is removed before window teardown.
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), FOCUS, WPARAM(0), LPARAM(0)) };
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
    hooks: [HWINEVENTHOOK; 2],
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
            FOREGROUND_CHANNEL.store(hwnd.0 as isize, Ordering::Relaxed);
            let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_LOCATIONCHANGE].map(|event| {
                SetWinEventHook(
                    event,
                    event,
                    None,
                    Some(foreground_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            });
            Ok(Self {
                window: Window(hwnd),
                hooks,
            })
        }
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        FOREGROUND_CHANNEL.store(0, Ordering::Relaxed);
        for hook in self.hooks {
            if !hook.0.is_null() {
                // SAFETY: Events::new acquired these hooks.
                let _ = unsafe { UnhookWinEvent(hook) };
            }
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

pub fn desktop_parent() -> Result<HWND> {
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
        let send = |wparam, lparam| {
            SendMessageTimeoutW(
                progman,
                0x052C,
                WPARAM(wparam),
                LPARAM(lparam),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                700,
                None,
            )
        };
        let _ = send(0xD, 0x1);
        if let Ok(worker) = FindWindowExW(Some(progman), None, w!("WorkerW"), None) {
            return Ok(worker);
        }
        let mut found = HWND(null_mut());
        let _ = EnumWindows(Some(scan), LPARAM(&mut found as *mut HWND as isize));
        if !found.0.is_null() {
            return Ok(found);
        }
        // Older Explorer may need the unflagged request first.
        let _ = send(0, 0);
        let _ = EnumWindows(Some(scan), LPARAM(&mut found as *mut HWND as isize));
        if found.0.is_null() {
            bail!("Explorer has no compatible WorkerW wallpaper layer");
        }
        Ok(found)
    }
}

pub fn wallpaper_window(parent: HWND, bounds: Bounds) -> Result<Window> {
    // SAFETY: The class and parent are live; bounds include negative screen coordinates.
    unsafe {
        let module = GetModuleHandleW(None)?;
        let mut origin = POINT::default();
        let _ = ClientToScreen(parent, &mut origin);
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
            SURFACE_CLASS,
            w!("M7Wall wallpaper"),
            WS_CHILD | WS_VISIBLE,
            bounds.x - origin.x,
            bounds.y - origin.y,
            bounds.width as i32,
            bounds.height as i32,
            Some(parent),
            None,
            Some(module.into()),
            None,
        )?;
        Ok(Window(hwnd))
    }
}

pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: status is writable caller storage.
    unsafe { GetSystemPowerStatus(&mut status).is_ok() && status.ACLineStatus == 0 }
}

pub fn gaming(config: &Config) -> bool {
    if !config.gaming_mode {
        return false;
    }
    // SAFETY: Queries are read-only and opened process handles are closed.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }
        let mut class = [0; 80];
        let count = GetClassNameW(hwnd, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..count]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize != 0
        {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        if cloaked != 0 {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut image = [0; 1024];
        if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut size = image.len() as u32;
            let got = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(image.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = windows::Win32::Foundation::CloseHandle(process);
            if got {
                let path = String::from_utf16_lossy(&image[..size as usize]);
                let name = path.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
                if name == "m7wall-studio.exe" {
                    return false;
                }
                if config.game_exes.iter().any(|rule| rule == &name) {
                    return true;
                }
            }
        }
        if let Ok(state) = SHQueryUserNotificationState()
            && [
                QUNS_BUSY,
                QUNS_RUNNING_D3D_FULL_SCREEN,
                QUNS_PRESENTATION_MODE,
            ]
            .contains(&state)
        {
            return true;
        }
        // Maximized windows may keep captions; borderless windows often use WS_POPUP.
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        if IsZoomed(hwnd).as_bool() && style & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut rect = RECT::default();
        if !GetMonitorInfoW(monitor, &mut info).as_bool() || GetWindowRect(hwnd, &mut rect).is_err()
        {
            return false;
        }
        let m = info.rcMonitor;
        let overlap = (rect.right.min(m.right) - rect.left.max(m.left)).max(0) as i64
            * (rect.bottom.min(m.bottom) - rect.top.max(m.top)).max(0) as i64;
        let area = (m.right - m.left) as i64 * (m.bottom - m.top) as i64;
        area > 0 && overlap * 100 >= area * i64::from(config.game_threshold)
    }
}
