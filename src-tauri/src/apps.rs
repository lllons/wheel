//! Finds the windows Alt+Tab would show and groups them by app.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Serialize;
use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, SIZE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_FileDescription};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PWSTR};

#[derive(Clone, Serialize)]
pub struct App {
    pub name: String,
    /// PNG data URL, empty when Windows has no icon.
    pub icon: String,
    #[serde(skip)]
    pub windows: Vec<isize>,
}

/// Windows in most recently focused order.
static RECENT: Mutex<Vec<isize>> = Mutex::new(Vec::new());
/// App id -> (name, icon), because loading icons is slow.
static LOOKS: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);

pub fn touch(hwnd: HWND) {
    let mut recent = RECENT.lock().unwrap();
    // A focused dialog counts as its main window.
    for window in [hwnd, unsafe { GetAncestor(hwnd, GA_ROOTOWNER) }] {
        let window = window.0 as isize;
        recent.retain(|w| *w != window);
        recent.insert(0, window);
    }
    recent.truncate(256);
}

/// Every open app, most recently used first.
pub fn list() -> Vec<App> {
    let mut windows: Vec<isize> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize)) };
    {
        let recent = RECENT.lock().unwrap();
        // The sort is stable: windows not focused since we started stay in stacking order.
        windows.sort_by_key(|w| recent.iter().position(|r| r == w).unwrap_or(usize::MAX));
    }

    let mut apps: Vec<App> = Vec::new();
    let mut looks = LOOKS.lock().unwrap();
    let looks = looks.get_or_insert_default();
    for window in windows {
        let (id, sources) = identify(HWND(window as _));
        let (name, icon) = looks.entry(id).or_insert_with_key(|id| look(id, &sources));
        // By name, not id: browser profiles have their own ids but are the same app.
        match apps.iter_mut().find(|app| app.name == *name) {
            Some(app) => app.windows.push(window),
            None => apps.push(App { name: name.clone(), icon: icon.clone(), windows: vec![window] }),
        }
    }
    apps
}

pub fn title(hwnd: HWND) -> String {
    let mut text = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..len as usize])
}

pub fn accent() -> String {
    UISettings::new()
        .and_then(|s| s.GetColorValue(UIColorType::Accent))
        .map(|c| format!("#{:02x}{:02x}{:02x}", c.R, c.G, c.B))
        .unwrap_or_else(|_| "#5b8def".into())
}

unsafe extern "system" fn collect(hwnd: HWND, windows: LPARAM) -> BOOL {
    if unsafe { switchable(hwnd) } {
        unsafe { &mut *(windows.0 as *mut Vec<isize>) }.push(hwnd.0 as isize);
    }
    true.into()
}

unsafe fn switchable(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
            return false;
        }
        let style = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
        let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| IsWindowVisible(owner).as_bool());
        if !style.contains(WS_EX_APPWINDOW)
            && (owned || style.contains(WS_EX_TOOLWINDOW) || style.contains(WS_EX_NOACTIVATE))
        {
            return false;
        }
        // Cloaked covers suspended Store apps and windows on other virtual desktops.
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        cloaked == 0
    }
}

/// The app's id, plus shell paths to read its name and icon from, best first.
fn identify(hwnd: HWND) -> (String, Vec<String>) {
    let (exe, package) = process(hwnd);
    let id = unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) }
        .and_then(|store| unsafe { store.GetValue(&PKEY_AppUserModel_ID) })
        .map(|value| value.to_string())
        .ok()
        .filter(|id| !id.is_empty())
        .or(package);
    let file = Path::new(&exe).file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    match id {
        Some(id) => (id.clone(), vec![format!("shell:AppsFolder\\{id}"), exe]),
        None => (file, vec![exe]),
    }
}

/// Executable path and, for packaged apps, the app id.
fn process(hwnd: HWND) -> (String, Option<String>) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (format!("process {pid}"), None);
        };
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let _ = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len)
            .inspect_err(|_| len = 0);
        let mut id = [0u16; 256];
        let mut id_len = id.len() as u32;
        let packaged = GetApplicationUserModelId(process, &mut id_len, Some(PWSTR(id.as_mut_ptr()))).is_ok();
        let _ = CloseHandle(process);
        (
            String::from_utf16_lossy(&path[..len as usize]),
            packaged.then(|| String::from_utf16_lossy(&id[..id_len.saturating_sub(1) as usize])),
        )
    }
}

fn look(id: &str, sources: &[String]) -> (String, String) {
    for source in sources {
        let Ok(item) = (unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(source), None) })
        else {
            continue;
        };
        let text = |raw: windows::core::Result<PWSTR>| unsafe {
            let raw = raw.ok()?;
            let text = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0 as _));
            text.filter(|t| !t.trim().is_empty())
        };
        let name = text(unsafe { item.GetString(&PKEY_FileDescription) })
            .or_else(|| text(unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }));
        return (name.unwrap_or_else(|| id.into()), icon(&item).unwrap_or_default());
    }
    (id.into(), String::new())
}

fn icon(item: &IShellItem2) -> Option<String> {
    const SIDE: i32 = 96;
    let mut pixels = vec![0u8; (SIDE * SIDE * 4) as usize];
    unsafe {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap = factory.GetImage(SIZE { cx: SIDE, cy: SIDE }, SIIGBF_ICONONLY).ok()?;
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE,
                biHeight: -SIDE, // top row first
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let rows =
            GetDIBits(dc, bitmap, 0, SIDE as u32, Some(pixels.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bitmap.into());
        if rows == 0 {
            return None;
        }
    }
    // Windows gives premultiplied BGRA; PNG wants straight RGBA.
    for p in pixels.as_chunks_mut::<4>().0 {
        let alpha = p[3].max(1) as u32;
        let straight = |c: u8| (c as u32 * 255 / alpha).min(255) as u8;
        (p[0], p[1], p[2]) = (straight(p[2]), straight(p[1]), straight(p[0]));
    }
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, SIDE as u32, SIDE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&pixels).ok()?;
    Some(format!("data:image/png;base64,{}", BASE64_STANDARD.encode(data)))
}
