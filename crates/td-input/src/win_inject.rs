//! Windows `SendInput` injector supporting physical scancodes, extended keys, Unicode text,
//! high-resolution scroll wheel, and multi-monitor virtual desktop absolute coordinates (Task 4.2).
#![cfg(windows)]
#![allow(unsafe_code)]

use td_proto::v1::input_event::Ev;
use td_proto::v1::{
    InputEvent, Key, MouseBtn, MouseButton, MouseMoveAbs, MouseMoveRel, MouseWheel,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::keymap::by_usb_hid;
use crate::{InputError, InputInjector, InputResult, PressedStateTracker};

pub struct WindowsInputInjector {
    tracker: PressedStateTracker,
    monitor_bounds: Option<(i32, i32, i32, i32)>,
}

impl Default for WindowsInputInjector {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsInputInjector {
    pub fn new() -> Self {
        Self {
            tracker: PressedStateTracker::new(),
            monitor_bounds: None,
        }
    }

    /// Set the active remote monitor bounds (x, y, width, height) in virtual desktop pixels
    /// so normalized `(0..1, 0..1)` mouse coordinates map pixel-perfectly to Monitor 1, 2, or 3.
    pub fn set_monitor_bounds(&mut self, x: i32, y: i32, width: i32, height: i32) {
        if width > 0 && height > 0 {
            self.monitor_bounds = Some((x, y, width, height));
        }
    }

    fn send_inputs(&self, inputs: &[INPUT]) -> InputResult<()> {
        if inputs.is_empty() {
            return Ok(());
        }
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            return Err(InputError::Platform(format!(
                "SendInput sent {sent}/{} events",
                inputs.len()
            )));
        }
        Ok(())
    }

    fn inject_key(&mut self, k: &Key) -> InputResult<()> {
        let (scancode, extended) = if k.scancode != 0 {
            (k.scancode as u16, k.extended)
        } else if let Some(mapped) = by_usb_hid(k.usb_hid as u16) {
            (mapped.win_scancode, mapped.win_extended)
        } else {
            return Ok(());
        };

        self.tracker.record_key(scancode, extended, k.down);

        let mut flags = KEYEVENTF_SCANCODE;
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !k.down {
            flags |= KEYEVENTF_KEYUP;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: Default::default(),
                    wScan: scancode,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        self.send_inputs(&[input])
    }

    fn inject_mouse_abs(&self, m: &MouseMoveAbs) -> InputResult<()> {
        let u = f64::from(m.x.clamp(0.0, 1.0));
        let v = f64::from(m.y.clamp(0.0, 1.0));
        let (dx, dy, flags) = if let Some((mx, my, mw, mh)) = self.monitor_bounds {
            let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
            let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
            let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1);
            let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(1);
            let px = mx as f64 + u * (mw - 1).max(1) as f64;
            let py = my as f64 + v * (mh - 1).max(1) as f64;
            let nx = (((px - vx as f64) * 65535.0) / (vw - 1).max(1) as f64)
                .round()
                .clamp(0.0, 65535.0) as i32;
            let ny = (((py - vy as f64) * 65535.0) / (vh - 1).max(1) as f64)
                .round()
                .clamp(0.0, 65535.0) as i32;
            (
                nx,
                ny,
                MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            )
        } else {
            (
                (u * 65535.0).round() as i32,
                (v * 65535.0).round() as i32,
                MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
            )
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        self.send_inputs(&[input])
    }

    fn inject_mouse_rel(&self, m: &MouseMoveRel) -> InputResult<()> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: m.dx,
                    dy: m.dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        self.send_inputs(&[input])
    }

    fn inject_mouse_button(&mut self, b: &MouseButton) -> InputResult<()> {
        let btn = MouseBtn::try_from(b.button).unwrap_or(MouseBtn::Unspecified);
        self.tracker.record_button(btn, b.down);

        let (flags, data) = match (btn, b.down) {
            (MouseBtn::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
            (MouseBtn::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
            (MouseBtn::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
            (MouseBtn::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
            (MouseBtn::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
            (MouseBtn::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
            (MouseBtn::X1, true) => (MOUSEEVENTF_XDOWN, 1),
            (MouseBtn::X1, false) => (MOUSEEVENTF_XUP, 1),
            (MouseBtn::X2, true) => (MOUSEEVENTF_XDOWN, 2),
            (MouseBtn::X2, false) => (MOUSEEVENTF_XUP, 2),
            (MouseBtn::Unspecified, _) => return Ok(()),
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: data,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        self.send_inputs(&[input])
    }

    fn inject_wheel(&self, w: &MouseWheel) -> InputResult<()> {
        let mut batch = Vec::with_capacity(2);
        if w.dy != 0 {
            batch.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: w.dy as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
        if w.dx != 0 {
            batch.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: w.dx as u32,
                        dwFlags: MOUSEEVENTF_HWHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
        self.send_inputs(&batch)
    }

    fn inject_unicode_text(&self, text: &str) -> InputResult<()> {
        let mut batch = Vec::with_capacity(text.len() * 2);
        for unit in text.encode_utf16() {
            batch.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: Default::default(),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
            batch.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: Default::default(),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
        self.send_inputs(&batch)
    }
}

impl InputInjector for WindowsInputInjector {
    fn backend_name(&self) -> &'static str {
        "windows-sendinput"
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
            Ev::Text(t) => self.inject_unicode_text(&t.text),
            Ev::ReleaseAll(_) => self.release_all(),
        }
    }

    fn release_all(&mut self) -> InputResult<()> {
        for ev in self.tracker.drain_release_events() {
            self.inject(&ev)?;
        }
        Ok(())
    }
}
