//! Native macOS input injection via CoreGraphics (`CGEventPost`) and permission checks (Task 4.3).
#![cfg(target_os = "macos")]
#![allow(unsafe_code)]

use std::ffi::c_void;

use td_proto::v1::input_event::Ev;
use td_proto::v1::{
    InputEvent, Key, MouseBtn, MouseButton, MouseMoveAbs, MouseMoveRel, MouseWheel,
};

use crate::keymap::by_usb_hid;
use crate::{InputInjector, InputResult, PressedStateTracker};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

type CGEventRef = *mut c_void;
type CGEventSourceRef = *const c_void;
type CGDirectDisplayID = u32;

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_SCROLL_EVENT_UNIT_PIXEL: u32 = 0;

// CGEventType values
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;
const K_CG_EVENT_RIGHT_MOUSE_DRAGGED: u32 = 7;
const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
const K_CG_EVENT_OTHER_MOUSE_UP: u32 = 26;
const K_CG_EVENT_OTHER_MOUSE_DRAGGED: u32 = 27;

const K_CG_MOUSE_EVENT_CLICK_STATE: u32 = 1;

// CGEventFlags modifier bitmasks
const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 0x0002_0000;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x0004_0000;
const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;

// CGMouseButton values
const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_MOUSE_BUTTON_CENTER: u32 = 2;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> CGDirectDisplayID;
    fn CGDisplayBounds(display: CGDirectDisplayID) -> CGRect;
    fn CGEventCreateMouseEvent(
        source: CGEventSourceRef,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> CGEventRef;
    fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        virtual_key: u16,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventCreateScrollWheelEvent(
        source: CGEventSourceRef,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
    ) -> CGEventRef;
    fn CGEventPost(tap: u32, event: CGEventRef);
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventSetIntegerValueField(event: CGEventRef, field: u32, value: i64);
    fn CGEventKeyboardSetUnicodeString(
        event: CGEventRef,
        string_length: usize,
        unicode_string: *const u16,
    );
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

/// Check whether macOS Screen Recording permission has been granted.
pub fn has_screen_recording_permission() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// Trigger the native macOS Screen Recording permission prompt.
pub fn request_screen_recording_permission() -> bool {
    unsafe { CGRequestScreenCaptureAccess() }
}

/// Check whether macOS Accessibility permission (required for remote mouse/keyboard control) is granted.
pub fn has_accessibility_permission() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub struct MacOsInputInjector {
    tracker: PressedStateTracker,
    last_pos: CGPoint,
    left_down: bool,
    right_down: bool,
    middle_down: bool,
    last_click_at: Option<std::time::Instant>,
    last_click_pos: CGPoint,
    click_count: i64,
    mod_flags: u64,
}

impl Default for MacOsInputInjector {
    fn default() -> Self {
        Self::new()
    }
}

impl MacOsInputInjector {
    pub fn new() -> Self {
        Self {
            tracker: PressedStateTracker::new(),
            last_pos: CGPoint { x: 0.0, y: 0.0 },
            left_down: false,
            right_down: false,
            middle_down: false,
            last_click_at: None,
            last_click_pos: CGPoint { x: 0.0, y: 0.0 },
            click_count: 1,
            mod_flags: 0,
        }
    }

    fn post_and_release(ev: CGEventRef) {
        if !ev.is_null() {
            unsafe {
                CGEventPost(K_CG_HID_EVENT_TAP, ev);
                CFRelease(ev.cast());
            }
        }
    }

    fn move_event_type(&self) -> (u32, u32) {
        if self.left_down {
            (K_CG_EVENT_LEFT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_LEFT)
        } else if self.right_down {
            (K_CG_EVENT_RIGHT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_RIGHT)
        } else if self.middle_down {
            (K_CG_EVENT_OTHER_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_CENTER)
        } else {
            (K_CG_EVENT_MOUSE_MOVED, K_CG_MOUSE_BUTTON_LEFT)
        }
    }

    fn inject_mouse_abs(&mut self, m: &MouseMoveAbs) {
        let bounds = unsafe { CGDisplayBounds(CGMainDisplayID()) };
        let pt = CGPoint {
            x: bounds.origin.x + (m.x.clamp(0.0, 1.0) as f64) * bounds.size.width,
            y: bounds.origin.y + (m.y.clamp(0.0, 1.0) as f64) * bounds.size.height,
        };
        self.last_pos = pt;
        let (ev_type, cg_btn) = self.move_event_type();
        let ev = unsafe { CGEventCreateMouseEvent(std::ptr::null(), ev_type, pt, cg_btn) };
        Self::post_and_release(ev);
    }

    fn inject_mouse_rel(&mut self, m: &MouseMoveRel) {
        let bounds = unsafe { CGDisplayBounds(CGMainDisplayID()) };
        let pt = CGPoint {
            x: (self.last_pos.x + m.dx as f64)
                .clamp(bounds.origin.x, bounds.origin.x + bounds.size.width),
            y: (self.last_pos.y + m.dy as f64)
                .clamp(bounds.origin.y, bounds.origin.y + bounds.size.height),
        };
        self.last_pos = pt;
        let (ev_type, cg_btn) = self.move_event_type();
        let ev = unsafe { CGEventCreateMouseEvent(std::ptr::null(), ev_type, pt, cg_btn) };
        Self::post_and_release(ev);
    }

    fn inject_mouse_button(&mut self, b: &MouseButton) {
        let btn = MouseBtn::try_from(b.button).unwrap_or(MouseBtn::Unspecified);
        self.tracker.record_button(btn, b.down);
        match btn {
            MouseBtn::Left => self.left_down = b.down,
            MouseBtn::Right => self.right_down = b.down,
            MouseBtn::Middle => self.middle_down = b.down,
            _ => {}
        }

        let (ev_type, cg_btn) = match (btn, b.down) {
            (MouseBtn::Left, true) => {
                let now = std::time::Instant::now();
                let is_multi = self.last_click_at.is_some_and(|prev| {
                    now.duration_since(prev) < std::time::Duration::from_millis(450)
                        && (self.last_pos.x - self.last_click_pos.x).abs() < 8.0
                        && (self.last_pos.y - self.last_click_pos.y).abs() < 8.0
                });
                self.click_count = if is_multi {
                    (self.click_count + 1).min(3)
                } else {
                    1
                };
                self.last_click_at = Some(now);
                self.last_click_pos = self.last_pos;
                (K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_LEFT)
            }
            (MouseBtn::Left, false) => (K_CG_EVENT_LEFT_MOUSE_UP, K_CG_MOUSE_BUTTON_LEFT),
            (MouseBtn::Right, true) => (K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_RIGHT),
            (MouseBtn::Right, false) => (K_CG_EVENT_RIGHT_MOUSE_UP, K_CG_MOUSE_BUTTON_RIGHT),
            (MouseBtn::Middle, true) => (K_CG_EVENT_OTHER_MOUSE_DOWN, K_CG_MOUSE_BUTTON_CENTER),
            (MouseBtn::Middle, false) => (K_CG_EVENT_OTHER_MOUSE_UP, K_CG_MOUSE_BUTTON_CENTER),
            _ => return,
        };
        let ev =
            unsafe { CGEventCreateMouseEvent(std::ptr::null(), ev_type, self.last_pos, cg_btn) };
        if !ev.is_null() && btn == MouseBtn::Left {
            unsafe {
                CGEventSetIntegerValueField(ev, K_CG_MOUSE_EVENT_CLICK_STATE, self.click_count);
            }
        }
        Self::post_and_release(ev);
    }

    fn inject_wheel(&self, w: &MouseWheel) {
        let ev = unsafe {
            CGEventCreateScrollWheelEvent(
                std::ptr::null(),
                K_CG_SCROLL_EVENT_UNIT_PIXEL,
                2,
                w.dy,
                w.dx,
            )
        };
        Self::post_and_release(ev);
    }

    fn inject_key(&mut self, k: &Key) {
        let Some(mapped) = by_usb_hid(k.usb_hid as u16) else {
            return;
        };
        // Track active macOS modifier flags so Shift/Ctrl/Option/Cmd combinations work natively
        let flag_bit = match k.usb_hid {
            0xE1 | 0xE5 => K_CG_EVENT_FLAG_MASK_SHIFT,
            0xE0 | 0xE4 => K_CG_EVENT_FLAG_MASK_CONTROL,
            0xE2 | 0xE6 => K_CG_EVENT_FLAG_MASK_ALTERNATE,
            0xE3 | 0xE7 => K_CG_EVENT_FLAG_MASK_COMMAND,
            _ => 0,
        };
        if flag_bit != 0 {
            if k.down {
                self.mod_flags |= flag_bit;
            } else {
                self.mod_flags &= !flag_bit;
            }
        }
        self.tracker.record_key(mapped.mac_keycode, false, k.down);
        let ev =
            unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), mapped.mac_keycode, k.down) };
        if !ev.is_null() {
            unsafe {
                CGEventSetFlags(ev, self.mod_flags);
            }
            Self::post_and_release(ev);
        }
    }

    fn inject_unicode_text(&self, text: &str) {
        for ch in text.chars() {
            let mut utf16 = [0u16; 2];
            let slice = ch.encode_utf16(&mut utf16);
            let down = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), 0, true) };
            if !down.is_null() {
                unsafe {
                    CGEventKeyboardSetUnicodeString(down, slice.len(), slice.as_ptr());
                }
                Self::post_and_release(down);
            }
            let up = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), 0, false) };
            if !up.is_null() {
                unsafe {
                    CGEventKeyboardSetUnicodeString(up, slice.len(), slice.as_ptr());
                }
                Self::post_and_release(up);
            }
        }
    }
}

impl InputInjector for MacOsInputInjector {
    fn backend_name(&self) -> &'static str {
        "macos-cgevent"
    }

    fn inject(&mut self, event: &InputEvent) -> InputResult<()> {
        let Some(ev) = &event.ev else {
            return Ok(());
        };
        match ev {
            Ev::MouseAbs(m) => self.inject_mouse_abs(m),
            Ev::MouseRel(m) => self.inject_mouse_rel(m),
            Ev::MouseButton(b) => self.inject_mouse_button(b),
            Ev::MouseWheel(w) => self.inject_wheel(w),
            Ev::Key(k) => self.inject_key(k),
            Ev::ReleaseAll(_) => return self.release_all(),
            Ev::Text(t) => self.inject_unicode_text(&t.text),
        }
        Ok(())
    }

    fn release_all(&mut self) -> InputResult<()> {
        for ev in self.tracker.drain_release_events() {
            self.inject(&ev)?;
        }
        Ok(())
    }
}
