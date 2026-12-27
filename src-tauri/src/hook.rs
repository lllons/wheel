//! Global keyboard and mouse hooks. Callbacks only decide and forward; the wheel thread does the work,
//! because Windows drops hooks that respond slowly.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::apps;

pub enum Msg {
    Start { back: bool },
    Step { back: bool },
    Pick(usize),
    Mouse(POINT),
    Scroll { back: bool },
    Commit,
    Cancel,
}

/// Unassigned key: pressing it while Alt is down stops the focused app opening its menu bar.
pub const DUMMY_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

pub static ENABLED: AtomicBool = AtomicBool::new(true);
/// Alt+Tab is in progress.
pub static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The wheel is on screen, so the mouse belongs to it.
pub static VISIBLE: AtomicBool = AtomicBool::new(false);

static TX: OnceLock<Sender<Msg>> = OnceLock::new();
static TAB_DOWN: AtomicBool = AtomicBool::new(false);
static CLICK_DOWN: AtomicBool = AtomicBool::new(false);
static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);

pub fn start(tx: Sender<Msg>) {
    let _ = TX.set(tx);
    std::thread::spawn(|| unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), Some(HINSTANCE::default()), 0)
            .expect("could not hook the keyboard");
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = DispatchMessageW(&msg);
        }
    });
}

fn send(msg: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(msg);
    }
}

fn end(msg: Msg) {
    ACTIVE.store(false, SeqCst);
    let hook = MOUSE_HOOK.swap(0, SeqCst);
    if hook != 0 {
        let _ = unsafe { UnhookWindowsHookEx(HHOOK(hook as _)) };
    }
    send(msg);
}

fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

unsafe extern "system" fn foreground(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    apps::touch(hwnd);
}

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let down = !key.flags.contains(LLKHF_UP);
        if on_key(VIRTUAL_KEY(key.vkCode as u16), down, key.flags.contains(LLKHF_ALTDOWN)) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Returns true to keep the key from every other app.
fn on_key(key: VIRTUAL_KEY, down: bool, alt: bool) -> bool {
    let active = ACTIVE.load(SeqCst);
    match key {
        // Ctrl+Alt+Tab stays with Windows.
        VK_TAB if down && (active || alt && ENABLED.load(SeqCst) && !held(VK_CONTROL)) => {
            // Ignore auto-repeat, so holding Tab as well as Alt does not spin the wheel.
            if !TAB_DOWN.swap(true, SeqCst) {
                let back = held(VK_SHIFT);
                if active {
                    send(Msg::Step { back });
                } else {
                    ACTIVE.store(true, SeqCst);
                    if MOUSE_HOOK.load(SeqCst) == 0
                        && let Ok(hook) = unsafe {
                            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), Some(HINSTANCE::default()), 0)
                        }
                    {
                        MOUSE_HOOK.store(hook.0 as isize, SeqCst);
                    }
                    send(Msg::Start { back });
                }
            }
            true
        }
        VK_TAB if !down => TAB_DOWN.swap(false, SeqCst),
        VK_MENU | VK_LMENU | VK_RMENU => {
            if active && !down {
                end(Msg::Commit);
            }
            false
        }
        VK_ESCAPE if active && down => {
            end(Msg::Cancel);
            true
        }
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | DUMMY_KEY => false,
        _ if active && down => {
            if (VK_1.0..=VK_9.0).contains(&key.0) {
                send(Msg::Pick((key.0 - VK_1.0) as usize));
            }
            // Otherwise Alt+F4 and friends would hit the app behind the wheel.
            true
        }
        _ => false,
    }
}

unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && ACTIVE.load(SeqCst) && VISIBLE.load(SeqCst) {
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        match wparam.0 as u32 {
            WM_MOUSEMOVE => send(Msg::Mouse(info.pt)),
            WM_MOUSEWHEEL => {
                send(Msg::Scroll { back: (info.mouseData >> 16) as i16 > 0 });
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => {
                CLICK_DOWN.store(true, SeqCst);
                return LRESULT(1);
            }
            // Act on release, so the app underneath never gets half a click.
            WM_LBUTTONUP if CLICK_DOWN.swap(false, SeqCst) => {
                end(Msg::Commit);
                return LRESULT(1);
            }
            _ => {}
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
