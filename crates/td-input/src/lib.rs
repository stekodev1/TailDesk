//! Remote input capture helpers, cross-platform HID keymap, Windows SendInput injector,
//! stuck-key `ReleaseAll` tracker, and synchronized local cursor state (Phase 4).

pub mod keymap;
pub mod kvm;
#[cfg(target_os = "macos")]
pub mod mac_inject;
#[cfg(windows)]
pub mod win_inject;

use std::collections::BTreeSet;

use td_proto::v1::input_event::Ev;
use td_proto::v1::{InputEvent, Key, MouseBtn, MouseButton};
use thiserror::Error;

pub use keymap::{by_linux_evdev, by_mac_keycode, by_usb_hid, by_win_scancode, KeyMapping, KEYMAP};

#[derive(Debug, Error)]
pub enum InputError {
    #[error("Platform input injection error: {0}")]
    Platform(String),

    #[error("Input injection unsupported on this platform")]
    Unsupported,
}

pub type InputResult<T> = Result<T, InputError>;

pub trait InputInjector: Send {
    fn backend_name(&self) -> &'static str;
    fn inject(&mut self, event: &InputEvent) -> InputResult<()>;
    fn release_all(&mut self) -> InputResult<()>;
}

/// Tracks currently pressed keys and mouse buttons so losing focus or disconnecting
/// can synthesize exact key-up / button-up events (`ReleaseAll`, Task 4.5).
#[derive(Debug, Default)]
pub struct PressedStateTracker {
    keys: BTreeSet<(u16, bool)>,
    buttons: BTreeSet<i32>,
}

impl PressedStateTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_key(&mut self, scancode: u16, extended: bool, down: bool) {
        if down {
            self.keys.insert((scancode, extended));
        } else {
            self.keys.remove(&(scancode, extended));
        }
    }

    pub fn record_button(&mut self, btn: MouseBtn, down: bool) {
        if down {
            self.buttons.insert(btn as i32);
        } else {
            self.buttons.remove(&(btn as i32));
        }
    }

    pub fn active_key_count(&self) -> usize {
        self.keys.len()
    }

    pub fn active_button_count(&self) -> usize {
        self.buttons.len()
    }

    /// Drain all currently held keys and buttons into synthetic release `InputEvent`s.
    pub fn drain_release_events(&mut self) -> Vec<InputEvent> {
        let mut events = Vec::with_capacity(self.keys.len() + self.buttons.len());
        let keys: Vec<_> = std::mem::take(&mut self.keys).into_iter().collect();
        for (scancode, extended) in keys {
            events.push(InputEvent {
                ts_us: 0,
                ev: Some(Ev::Key(Key {
                    scancode: scancode as u32,
                    extended,
                    down: false,
                    usb_hid: 0,
                })),
            });
        }
        let buttons: Vec<_> = std::mem::take(&mut self.buttons).into_iter().collect();
        for button in buttons {
            events.push(InputEvent {
                ts_us: 0,
                ev: Some(Ev::MouseButton(MouseButton {
                    button,
                    down: false,
                })),
            });
        }
        events
    }
}

/// Viewer-side cursor synchronization state (Task 4.6) to avoid double-cursor artifacts.
#[derive(Debug, Clone, Default)]
pub struct ViewerCursorState {
    pub relative_mouse_mode: bool,
    pub show_remote_cursor: bool,
    pub remote_shape_hash: Option<u64>,
    pub remote_visible: bool,
}

impl ViewerCursorState {
    /// Returns true if the OS cursor should be hidden (either in relative mouse mode or while rendering remote cursor locally).
    pub fn should_hide_os_cursor(&self) -> bool {
        self.relative_mouse_mode || (self.show_remote_cursor && self.remote_visible)
    }
}

/// Recording/mock injector for headless integration tests.
#[derive(Debug, Default)]
pub struct MockInputInjector {
    pub received: Vec<InputEvent>,
    tracker: PressedStateTracker,
}

impl InputInjector for MockInputInjector {
    fn backend_name(&self) -> &'static str {
        "mock-injector"
    }

    fn inject(&mut self, event: &InputEvent) -> InputResult<()> {
        match &event.ev {
            Some(Ev::Key(k)) => self
                .tracker
                .record_key(k.scancode as u16, k.extended, k.down),
            Some(Ev::MouseButton(b)) => self.tracker.record_button(
                MouseBtn::try_from(b.button).unwrap_or(MouseBtn::Unspecified),
                b.down,
            ),
            Some(Ev::ReleaseAll(_)) => return self.release_all(),
            _ => {}
        }
        self.received.push(event.clone());
        Ok(())
    }

    fn release_all(&mut self) -> InputResult<()> {
        let releases = self.tracker.drain_release_events();
        self.received.extend(releases);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use td_proto::v1::ReleaseAll;

    #[test]
    fn keymap_cross_platform_lookups_are_consistent_and_unique() {
        assert!(KEYMAP.len() >= 60);
        // Letter A
        let a = by_usb_hid(0x04).expect("HID A");
        assert_eq!(by_win_scancode(a.win_scancode, a.win_extended), Some(a));
        assert_eq!(by_mac_keycode(a.mac_keycode), Some(a));
        assert_eq!(by_linux_evdev(a.linux_evdev), Some(a));

        // Spanish Ñ position (HID 0x33) & AltGr (HID 0xE6)
        let enye = by_usb_hid(0x33).expect("HID Semicolon/Ñ");
        assert_eq!(enye.win_scancode, 0x27);
        let altgr = by_usb_hid(0xE6).expect("HID AltGr");
        assert!(altgr.win_extended);
    }

    #[test]
    fn release_all_emits_up_events_for_all_held_keys_and_buttons() {
        let mut mock = MockInputInjector::default();
        mock.inject(&InputEvent {
            ts_us: 1,
            ev: Some(Ev::Key(Key {
                scancode: 0x1D,
                extended: false,
                down: true,
                usb_hid: 0xE0,
            })),
        })
        .unwrap();
        mock.inject(&InputEvent {
            ts_us: 2,
            ev: Some(Ev::MouseButton(MouseButton {
                button: MouseBtn::Left as i32,
                down: true,
            })),
        })
        .unwrap();

        mock.inject(&InputEvent {
            ts_us: 3,
            ev: Some(Ev::ReleaseAll(ReleaseAll {})),
        })
        .unwrap();

        // Expect 2 original events + 2 synthesized release events (key up + button up)
        assert_eq!(mock.received.len(), 4);
        assert!(matches!(
            &mock.received[2].ev,
            Some(Ev::Key(Key {
                scancode: 0x1D,
                down: false,
                ..
            }))
        ));
        assert!(matches!(
            &mock.received[3].ev,
            Some(Ev::MouseButton(MouseButton { down: false, .. }))
        ));
    }

    #[test]
    fn viewer_cursor_state_prevents_double_cursor() {
        let mut st = ViewerCursorState {
            relative_mouse_mode: false,
            show_remote_cursor: true,
            remote_shape_hash: Some(42),
            remote_visible: true,
        };
        assert!(st.should_hide_os_cursor());
        st.show_remote_cursor = false;
        assert!(!st.should_hide_os_cursor());
        st.relative_mouse_mode = true;
        assert!(st.should_hide_os_cursor());
    }
}
