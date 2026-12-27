//! The Alt+Tab session: what is on the wheel, what is selected, and switching to it.

use std::f64::consts::TAU;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::apps::{self, App};
use crate::hook::{ACTIVE, DUMMY_KEY, Msg, VISIBLE};
use crate::settings;

/// Room around the disc for its shadow, in logical pixels.
const MARGIN: f64 = 24.0;
/// Mouse travel before the mouse takes over the selection, in logical pixels.
const DEAD_ZONE: f64 = 30.0;

/// Sizes in logical pixels, measured from the centre of the wheel.
#[derive(Clone, Copy, Serialize)]
struct Layout {
    half: f64,
    outer: f64,
    hub: f64,
    /// x, y, width, height
    preview: [f64; 4],
}

/// Past 8 apps the wheel grows so slices keep their width, until it fills the screen.
fn layout(size: f64, count: usize, screen: f64) -> Layout {
    let max = screen - 2.0 * MARGIN;
    let base = size.min(max);
    let outer = (base * count.max(8) as f64 / 8.0).min(max) / 2.0;
    let hub = outer - base * 0.22;
    let (w, h) = (hub * 1.28, hub * 0.8);
    Layout { half: outer + MARGIN, outer, hub, preview: [-w / 2.0, -h / 2.0 + hub * 0.03, w, h] }
}

/// The slice in the direction of (dx, dy). Slice 0 is at the top, then clockwise. Screen y grows downward.
fn slice_at(dx: f64, dy: f64, count: usize) -> usize {
    let turn = dx.atan2(-dy) / TAU;
    (turn * count as f64).round().rem_euclid(count as f64) as usize
}

fn step(from: usize, back: bool, count: usize) -> usize {
    (from + if back { count - 1 } else { 1 }) % count
}

#[derive(Clone, Serialize)]
struct Slice<'a> {
    name: &'a str,
    icon: &'a str,
    count: usize,
}

#[derive(Clone, Serialize)]
struct Selection {
    selected: usize,
    window: usize,
    title: String,
    preview: bool,
}

#[derive(Clone, Serialize)]
struct Open<'a> {
    #[serde(flatten)]
    layout: Layout,
    accent: String,
    apps: Vec<Slice<'a>>,
    /// Slice 0 is the app in front right now.
    current: bool,
    selection: Selection,
}

/// Set once the wheel is on screen.
struct Shown {
    layout: Layout,
    scale: f64,
    centre: POINT,
    /// Where to put the cursor back.
    cursor: POINT,
    mouse: POINT,
    /// Set by the keyboard: small movements from here must not undo a Tab press.
    anchor: Option<POINT>,
    thumbnail: isize,
}

struct Session {
    apps: Vec<App>,
    current: bool,
    selected: usize,
    window: usize,
    show_at: Instant,
    shown: Option<Shown>,
}

struct Wheel {
    overlay: WebviewWindow,
    hwnd: HWND,
}

pub fn start(app: &AppHandle) -> tauri::Result<Sender<Msg>> {
    let overlay = app.get_webview_window("wheel").expect("wheel window in tauri.conf.json");
    let hwnd = overlay.hwnd()?;
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0;
        SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
    }
    let hwnd = hwnd.0 as isize;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        apps::list(); // load icons now, so the first wheel is quick
        Wheel { overlay, hwnd: HWND(hwnd as _) }.run(rx);
    });
    Ok(tx)
}

#[tauri::command]
pub fn hide_wheel(app: AppHandle) {
    // A new Alt+Tab may already have reopened it.
    if !VISIBLE.load(SeqCst)
        && let Some(hwnd) = app.get_webview_window("wheel").and_then(|w| w.hwnd().ok())
    {
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

impl Wheel {
    fn run(&self, rx: Receiver<Msg>) {
        let mut session: Option<Session> = None;
        loop {
            let msg = match &session {
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(s) => {
                    let tick = Duration::from_millis(100);
                    let wait = if s.shown.is_some() { tick } else { s.show_at - Instant::now() };
                    rx.recv_timeout(wait.min(tick))
                }
            };
            match msg {
                Err(RecvTimeoutError::Disconnected) => return,
                // Alt was released where hooks cannot see it, such as the lock screen.
                Err(RecvTimeoutError::Timeout) if !alt_held() => {
                    ACTIVE.store(false, SeqCst);
                    self.close(session.take());
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Msg::Start { back }) => {
                    self.close(session.take());
                    session = begin(back);
                }
                Ok(Msg::Cancel) => self.close(session.take()),
                Ok(Msg::Commit) => {
                    let target = session.as_ref().map(|s| s.apps[s.selected].windows[s.window]);
                    self.close(session.take());
                    if let Some(target) = target {
                        activate(HWND(target as _));
                    }
                }
                Ok(msg) => {
                    if let Some(s) = &mut session
                        && s.apply(msg)
                        && s.shown.is_some()
                    {
                        self.select(s);
                    }
                }
            }
            if let Some(s) = &mut session
                && s.shown.is_none()
                && Instant::now() >= s.show_at
            {
                self.open(s);
            }
        }
    }

    fn open(&self, s: &mut Session) {
        let mut cursor = POINT::default();
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut dpi_y) = (96, 96);
        unsafe {
            let _ = GetCursorPos(&mut cursor);
            let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(monitor, &mut info);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        }
        let area = info.rcWork;
        let scale = dpi as f64 / 96.0;
        let screen = (area.right - area.left).min(area.bottom - area.top) as f64 / scale;
        let layout = layout(settings::get().size as f64, s.apps.len(), screen);
        let centre = POINT { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
        let half = (layout.half * scale) as i32;

        let _ = self.overlay.emit_to("wheel", "open", Open {
            layout,
            accent: apps::accent(),
            apps: s.apps.iter().map(|a| Slice { name: &a.name, icon: &a.icon, count: a.windows.len() }).collect(),
            current: s.current,
            selection: s.selection(),
        });
        unsafe {
            let (x, y) = (centre.x - half, centre.y - half);
            // Move first: crossing to a monitor with another scale makes Windows resize the window.
            let _ = SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, half * 2, half * 2, flags);
            // From the centre, moving the mouse any way points at a slice.
            let _ = SetCursorPos(centre.x, centre.y);
        }
        s.shown = Some(Shown { layout, scale, centre, cursor, mouse: centre, anchor: None, thumbnail: 0 });
        self.preview(s);
        VISIBLE.store(true, SeqCst);
    }

    fn select(&self, s: &mut Session) {
        let _ = self.overlay.emit_to("wheel", "select", s.selection());
        self.preview(s);
    }

    /// Windows draws the live thumbnail straight onto the overlay, above the page.
    fn preview(&self, s: &mut Session) {
        let source = s.target();
        let Some(shown) = &mut s.shown else { return };
        unsafe {
            if shown.thumbnail != 0 {
                let _ = DwmUnregisterThumbnail(shown.thumbnail);
                shown.thumbnail = 0;
            }
            if IsIconic(source).as_bool() {
                return;
            }
            let Ok(thumbnail) = DwmRegisterThumbnail(self.hwnd, source) else { return };
            shown.thumbnail = thumbnail;
            let Ok(size) = DwmQueryThumbnailSourceSize(thumbnail) else { return };
            let [x, y, w, h] = shown.layout.preview.map(|v| v * shown.scale);
            let half = shown.layout.half * shown.scale;
            let fit = (w / size.cx.max(1) as f64).min(h / size.cy.max(1) as f64);
            let (tw, th) = (size.cx as f64 * fit, size.cy as f64 * fit);
            let (left, top) = (half + x + (w - tw) / 2.0, half + y + (h - th) / 2.0);
            let _ = DwmUpdateThumbnailProperties(thumbnail, &DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
                rcDestination: RECT {
                    left: left as i32,
                    top: top as i32,
                    right: (left + tw) as i32,
                    bottom: (top + th) as i32,
                },
                fVisible: true.into(),
                ..Default::default()
            });
        }
    }

    fn close(&self, session: Option<Session>) {
        let Some(shown) = session.and_then(|s| s.shown) else { return };
        VISIBLE.store(false, SeqCst);
        unsafe {
            if shown.thumbnail != 0 {
                let _ = DwmUnregisterThumbnail(shown.thumbnail);
            }
            let _ = SetCursorPos(shown.cursor.x, shown.cursor.y);
        }
        let _ = self.overlay.emit_to("wheel", "close", ());
    }
}

fn begin(back: bool) -> Option<Session> {
    press_dummy_key();
    let foreground = unsafe { GetForegroundWindow() };
    apps::touch(foreground);
    let settings = settings::get();
    let mut apps = apps::list();
    apps.retain(|app| !settings.hidden.contains(&app.name));
    let owner = unsafe { GetAncestor(foreground, GA_ROOTOWNER) };
    let first = apps.first()?;
    let current = [foreground, owner].iter().any(|w| first.windows.contains(&(w.0 as isize)));
    let selected = match (back, current) {
        (true, _) => apps.len() - 1,
        (false, true) => 1 % apps.len(),
        (false, false) => 0,
    };
    let show_at = Instant::now() + Duration::from_millis(settings.delay as u64);
    Some(Session { apps, current, selected, window: 0, show_at, shown: None })
}

impl Session {
    /// Returns whether the selection changed.
    fn apply(&mut self, msg: Msg) -> bool {
        let count = self.apps.len();
        let before = (self.selected, self.window);
        if matches!(msg, Msg::Step { .. } | Msg::Pick(_) | Msg::Scroll { .. })
            && let Some(shown) = &mut self.shown
        {
            shown.anchor = Some(shown.mouse);
        }
        let selected = match msg {
            Msg::Step { back } => step(self.selected, back, count),
            Msg::Pick(slice) if slice < count => slice,
            Msg::Mouse(at) => match &mut self.shown {
                Some(shown) => {
                    shown.mouse = at;
                    let from = |p: POINT| ((at.x - p.x) as f64, (at.y - p.y) as f64);
                    let near = |(dx, dy): (f64, f64)| dx.hypot(dy) < DEAD_ZONE * shown.scale;
                    let (dx, dy) = from(shown.centre);
                    if near((dx, dy)) || shown.anchor.is_some_and(|p| near(from(p))) {
                        return false;
                    }
                    shown.anchor = None;
                    slice_at(dx, dy, count)
                }
                None => return false,
            },
            Msg::Scroll { back } => {
                self.window = step(self.window, back, self.apps[self.selected].windows.len());
                self.selected
            }
            _ => return false,
        };
        if selected != self.selected {
            (self.selected, self.window) = (selected, 0);
        }
        before != (self.selected, self.window)
    }

    fn target(&self) -> HWND {
        HWND(self.apps[self.selected].windows[self.window] as _)
    }

    fn selection(&self) -> Selection {
        let target = self.target();
        Selection {
            selected: self.selected,
            window: self.window,
            title: apps::title(target),
            preview: unsafe { !IsIconic(target).as_bool() },
        }
    }
}

fn alt_held() -> bool {
    unsafe { GetAsyncKeyState(VK_MENU.0 as i32) < 0 }
}

fn press_dummy_key() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: DUMMY_KEY, dwFlags: flags, ..Default::default() } },
    };
    let keys = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
}

fn activate(hwnd: HWND) {
    // Let the old window see Alt go up first, or it can think Alt is still held.
    let deadline = Instant::now() + Duration::from_millis(30);
    while alt_held() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        // Windows only lets the process that sent the latest input change the foreground window.
        let nudge = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
        SendInput(&[nudge], size_of::<INPUT>() as i32);
        // A window blocked by its own dialog must hand focus to that dialog.
        let popup = GetLastActivePopup(hwnd);
        let _ = SetForegroundWindow(if IsWindowVisible(popup).as_bool() { popup } else { hwnd });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_direction_picks_the_slice() {
        assert_eq!(slice_at(0.0, -50.0, 8), 0); // up
        assert_eq!(slice_at(50.0, 0.0, 8), 2); // right
        assert_eq!(slice_at(0.0, 50.0, 8), 4); // down
        assert_eq!(slice_at(-50.0, 0.0, 8), 6); // left
        assert_eq!(slice_at(-1.0, -50.0, 8), 0); // just left of the top wraps to 0
        assert_eq!(slice_at(30.0, 40.0, 1), 0);
    }

    #[test]
    fn tab_wraps_both_ways() {
        assert_eq!(step(7, false, 8), 0);
        assert_eq!(step(0, true, 8), 7);
        assert_eq!(step(0, true, 1), 0);
    }

    #[test]
    fn wheel_grows_past_eight_and_stops_at_the_screen() {
        assert_eq!(layout(440.0, 3, 760.0).outer, 220.0);
        assert_eq!(layout(440.0, 8, 760.0).outer, 220.0);
        assert_eq!(layout(440.0, 12, 760.0).outer, 330.0);
        assert_eq!(layout(440.0, 40, 760.0).outer, 356.0);
        assert!(layout(640.0, 40, 500.0).hub > 0.0);
    }
}
