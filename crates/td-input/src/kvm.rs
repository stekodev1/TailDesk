//! Real cross-platform Edge-Crossing Software KVM engine (Windows + macOS).
//! Monitors the physical OS cursor at 125 Hz; pushing past the configured screen edge
//! seamlessly warps control onto the paired remote computer over QUIC, and pushing back
//! across the return edge (or pressing Scroll Lock) returns control locally.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use td_proto::v1::input_event::Ev;
use td_proto::v1::{InputEvent, MouseBtn, MouseButton, MouseMoveAbs, ReleaseAll};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KvmEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl KvmEdge {
    pub fn from_str_name(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "left" => Self::Left,
            "top" => Self::Top,
            "bottom" => Self::Bottom,
            _ => Self::Right,
        }
    }
}

#[derive(Debug, Clone)]
pub struct KvmSettings {
    pub enabled: bool,
    pub edge: KvmEdge,
    pub locked: bool,
    pub resistance_ms: u32,
    pub speed_pct: u32,
}

impl Default for KvmSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            edge: KvmEdge::Right,
            locked: false,
            resistance_ms: 120,
            speed_pct: 100,
        }
    }
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_SCROLL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN,
    };

    pub fn screen_size() -> (i32, i32) {
        unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN).max(1),
                GetSystemMetrics(SM_CYSCREEN).max(1),
            )
        }
    }

    pub fn cursor_pos() -> Option<(i32, i32)> {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut pt).ok()? };
        Some((pt.x, pt.y))
    }

    pub fn set_cursor_pos(x: i32, y: i32) {
        unsafe {
            let _ = SetCursorPos(x, y);
        }
    }

    pub fn mouse_buttons() -> (bool, bool, bool) {
        unsafe {
            (
                (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0,
                (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0,
                (GetAsyncKeyState(VK_MBUTTON.0 as i32) as u16 & 0x8000) != 0,
            )
        }
    }

    pub fn is_scroll_lock_pressed() -> bool {
        unsafe { (GetAsyncKeyState(VK_SCROLL.0 as i32) as u16 & 0x8000) != 0 }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayBounds(display: u32) -> CGRect;
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
        fn CGWarpMouseCursorPosition(new_pos: CGPoint) -> i32;
        fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    pub fn screen_size() -> (i32, i32) {
        let b = unsafe { CGDisplayBounds(CGMainDisplayID()) };
        ((b.size.width as i32).max(1), (b.size.height as i32).max(1))
    }

    pub fn cursor_pos() -> Option<(i32, i32)> {
        unsafe {
            let ev = CGEventCreate(std::ptr::null());
            if ev.is_null() {
                return None;
            }
            let pt = CGEventGetLocation(ev);
            CFRelease(ev.cast());
            Some((pt.x as i32, pt.y as i32))
        }
    }

    pub fn set_cursor_pos(x: i32, y: i32) {
        unsafe {
            let _ = CGWarpMouseCursorPosition(CGPoint {
                x: x as f64,
                y: y as f64,
            });
        }
    }

    pub fn mouse_buttons() -> (bool, bool, bool) {
        // kCGEventSourceStateCombinedSessionState = 0
        unsafe {
            (
                CGEventSourceButtonState(0, 0),
                CGEventSourceButtonState(0, 1),
                CGEventSourceButtonState(0, 2),
            )
        }
    }

    pub fn is_scroll_lock_pressed() -> bool {
        false
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    pub fn screen_size() -> (i32, i32) {
        (1920, 1080)
    }
    pub fn cursor_pos() -> Option<(i32, i32)> {
        None
    }
    pub fn set_cursor_pos(_x: i32, _y: i32) {}
    pub fn mouse_buttons() -> (bool, bool, bool) {
        (false, false, false)
    }
    pub fn is_scroll_lock_pressed() -> bool {
        false
    }
}

/// Run the real 125 Hz edge-crossing KVM loop until `stop` becomes true.
/// Emits `InputEvent` messages to `emit_input` and notifies `on_state_change(remote_active)`.
pub fn run_kvm_edge_loop<F, S>(
    stop: Arc<AtomicBool>,
    settings: Arc<Mutex<KvmSettings>>,
    mut emit_input: F,
    mut on_state_change: S,
) where
    F: FnMut(InputEvent),
    S: FnMut(bool),
{
    let mut remote_active = false;
    let mut edge_hit_since: Option<Instant> = None;
    let mut rx: f32 = 0.5;
    let mut ry: f32 = 0.5;
    let mut prev_btns = (false, false, false);
    let mut prev_scroll_lock = false;

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(8));
        let cfg = settings.lock().expect("kvm settings").clone();
        if !cfg.enabled {
            if remote_active {
                remote_active = false;
                emit_input(InputEvent {
                    ts_us: 0,
                    ev: Some(Ev::ReleaseAll(ReleaseAll {})),
                });
                on_state_change(false);
            }
            edge_hit_since = None;
            continue;
        }

        let scroll_now = platform::is_scroll_lock_pressed();
        if scroll_now && !prev_scroll_lock && remote_active {
            // Emergency instant return via Scroll Lock
            remote_active = false;
            emit_input(InputEvent {
                ts_us: 0,
                ev: Some(Ev::ReleaseAll(ReleaseAll {})),
            });
            on_state_change(false);
        }
        prev_scroll_lock = scroll_now;

        let (sw, sh) = platform::screen_size();
        let Some((cx, cy)) = platform::cursor_pos() else {
            continue;
        };

        if !remote_active {
            if cfg.locked {
                edge_hit_since = None;
                continue;
            }
            let at_edge = match cfg.edge {
                KvmEdge::Right => cx >= sw - 2,
                KvmEdge::Left => cx <= 1,
                KvmEdge::Top => cy <= 1,
                KvmEdge::Bottom => cy >= sh - 2,
            };
            if at_edge {
                let since = edge_hit_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_millis(cfg.resistance_ms as u64) {
                    remote_active = true;
                    edge_hit_since = None;
                    let norm_x = (cx as f32 / sw as f32).clamp(0.02, 0.98);
                    let norm_y = (cy as f32 / sh as f32).clamp(0.02, 0.98);
                    (rx, ry) = match cfg.edge {
                        KvmEdge::Right => (0.02, norm_y),
                        KvmEdge::Left => (0.98, norm_y),
                        KvmEdge::Top => (norm_x, 0.98),
                        KvmEdge::Bottom => (norm_x, 0.02),
                    };
                    platform::set_cursor_pos(sw / 2, sh / 2);
                    prev_btns = platform::mouse_buttons();
                    emit_input(InputEvent {
                        ts_us: 0,
                        ev: Some(Ev::MouseAbs(MouseMoveAbs {
                            monitor: 0,
                            x: rx,
                            y: ry,
                        })),
                    });
                    on_state_change(true);
                }
            } else {
                edge_hit_since = None;
            }
        } else {
            let center_x = sw / 2;
            let center_y = sh / 2;
            let dx = cx - center_x;
            let dy = cy - center_y;
            if dx != 0 || dy != 0 {
                platform::set_cursor_pos(center_x, center_y);
                let scale = (cfg.speed_pct.clamp(50, 200) as f32) / 100.0;
                rx += (dx as f32 / sw as f32) * scale;
                ry += (dy as f32 / sh as f32) * scale;

                let returned = match cfg.edge {
                    KvmEdge::Right => rx < 0.0,
                    KvmEdge::Left => rx > 1.0,
                    KvmEdge::Top => ry > 1.0,
                    KvmEdge::Bottom => ry < 0.0,
                };
                if returned {
                    remote_active = false;
                    let (ret_x, ret_y) = match cfg.edge {
                        KvmEdge::Right => (sw - 12, (ry.clamp(0.02, 0.98) * sh as f32) as i32),
                        KvmEdge::Left => (12, (ry.clamp(0.02, 0.98) * sh as f32) as i32),
                        KvmEdge::Top => ((rx.clamp(0.02, 0.98) * sw as f32) as i32, 12),
                        KvmEdge::Bottom => ((rx.clamp(0.02, 0.98) * sw as f32) as i32, sh - 12),
                    };
                    platform::set_cursor_pos(ret_x, ret_y);
                    emit_input(InputEvent {
                        ts_us: 0,
                        ev: Some(Ev::ReleaseAll(ReleaseAll {})),
                    });
                    on_state_change(false);
                    continue;
                }

                rx = rx.clamp(0.0, 1.0);
                ry = ry.clamp(0.0, 1.0);
                emit_input(InputEvent {
                    ts_us: 0,
                    ev: Some(Ev::MouseAbs(MouseMoveAbs {
                        monitor: 0,
                        x: rx,
                        y: ry,
                    })),
                });
            }

            let cur_btns = platform::mouse_buttons();
            if cur_btns.0 != prev_btns.0 {
                emit_input(InputEvent {
                    ts_us: 0,
                    ev: Some(Ev::MouseButton(MouseButton {
                        button: MouseBtn::Left as i32,
                        down: cur_btns.0,
                    })),
                });
            }
            if cur_btns.1 != prev_btns.1 {
                emit_input(InputEvent {
                    ts_us: 0,
                    ev: Some(Ev::MouseButton(MouseButton {
                        button: MouseBtn::Right as i32,
                        down: cur_btns.1,
                    })),
                });
            }
            if cur_btns.2 != prev_btns.2 {
                emit_input(InputEvent {
                    ts_us: 0,
                    ev: Some(Ev::MouseButton(MouseButton {
                        button: MouseBtn::Middle as i32,
                        down: cur_btns.2,
                    })),
                });
            }
            prev_btns = cur_btns;
        }
    }
}
