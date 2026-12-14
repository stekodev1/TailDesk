//! Cross-platform USB HID <-> Windows scancode / macOS virtual key / Linux evdev mapping (Task 4.4).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyMapping {
    pub usb_hid: u16,
    pub win_scancode: u16,
    pub win_extended: bool,
    pub mac_keycode: u16,
    pub linux_evdev: u16,
}

/// Core USB HID Usage Page 0x07 mapping table covering A-Z, 0-9, F1-F12, arrows, modifiers,
/// navigation, and ISO/Spanish keys (Ñ, AltGr, etc.).
pub const KEYMAP: &[KeyMapping] = &[
    // Letters A-Z (HID 0x04..=0x1D)
    KeyMapping {
        usb_hid: 0x04,
        win_scancode: 0x1E,
        win_extended: false,
        mac_keycode: 0x00,
        linux_evdev: 30,
    }, // A
    KeyMapping {
        usb_hid: 0x05,
        win_scancode: 0x30,
        win_extended: false,
        mac_keycode: 0x0B,
        linux_evdev: 48,
    }, // B
    KeyMapping {
        usb_hid: 0x06,
        win_scancode: 0x2E,
        win_extended: false,
        mac_keycode: 0x08,
        linux_evdev: 46,
    }, // C
    KeyMapping {
        usb_hid: 0x07,
        win_scancode: 0x20,
        win_extended: false,
        mac_keycode: 0x02,
        linux_evdev: 32,
    }, // D
    KeyMapping {
        usb_hid: 0x08,
        win_scancode: 0x12,
        win_extended: false,
        mac_keycode: 0x0E,
        linux_evdev: 18,
    }, // E
    KeyMapping {
        usb_hid: 0x09,
        win_scancode: 0x21,
        win_extended: false,
        mac_keycode: 0x03,
        linux_evdev: 33,
    }, // F
    KeyMapping {
        usb_hid: 0x0A,
        win_scancode: 0x22,
        win_extended: false,
        mac_keycode: 0x05,
        linux_evdev: 34,
    }, // G
    KeyMapping {
        usb_hid: 0x0B,
        win_scancode: 0x23,
        win_extended: false,
        mac_keycode: 0x04,
        linux_evdev: 35,
    }, // H
    KeyMapping {
        usb_hid: 0x0C,
        win_scancode: 0x17,
        win_extended: false,
        mac_keycode: 0x22,
        linux_evdev: 23,
    }, // I
    KeyMapping {
        usb_hid: 0x0D,
        win_scancode: 0x24,
        win_extended: false,
        mac_keycode: 0x26,
        linux_evdev: 36,
    }, // J
    KeyMapping {
        usb_hid: 0x0E,
        win_scancode: 0x25,
        win_extended: false,
        mac_keycode: 0x28,
        linux_evdev: 37,
    }, // K
    KeyMapping {
        usb_hid: 0x0F,
        win_scancode: 0x26,
        win_extended: false,
        mac_keycode: 0x25,
        linux_evdev: 38,
    }, // L
    KeyMapping {
        usb_hid: 0x10,
        win_scancode: 0x32,
        win_extended: false,
        mac_keycode: 0x2E,
        linux_evdev: 50,
    }, // M
    KeyMapping {
        usb_hid: 0x11,
        win_scancode: 0x31,
        win_extended: false,
        mac_keycode: 0x2D,
        linux_evdev: 49,
    }, // N
    KeyMapping {
        usb_hid: 0x12,
        win_scancode: 0x18,
        win_extended: false,
        mac_keycode: 0x1F,
        linux_evdev: 24,
    }, // O
    KeyMapping {
        usb_hid: 0x13,
        win_scancode: 0x19,
        win_extended: false,
        mac_keycode: 0x23,
        linux_evdev: 25,
    }, // P
    KeyMapping {
        usb_hid: 0x14,
        win_scancode: 0x10,
        win_extended: false,
        mac_keycode: 0x0C,
        linux_evdev: 16,
    }, // Q
    KeyMapping {
        usb_hid: 0x15,
        win_scancode: 0x13,
        win_extended: false,
        mac_keycode: 0x0F,
        linux_evdev: 19,
    }, // R
    KeyMapping {
        usb_hid: 0x16,
        win_scancode: 0x1F,
        win_extended: false,
        mac_keycode: 0x01,
        linux_evdev: 31,
    }, // S
    KeyMapping {
        usb_hid: 0x17,
        win_scancode: 0x14,
        win_extended: false,
        mac_keycode: 0x11,
        linux_evdev: 20,
    }, // T
    KeyMapping {
        usb_hid: 0x18,
        win_scancode: 0x16,
        win_extended: false,
        mac_keycode: 0x20,
        linux_evdev: 22,
    }, // U
    KeyMapping {
        usb_hid: 0x19,
        win_scancode: 0x2F,
        win_extended: false,
        mac_keycode: 0x09,
        linux_evdev: 47,
    }, // V
    KeyMapping {
        usb_hid: 0x1A,
        win_scancode: 0x11,
        win_extended: false,
        mac_keycode: 0x0D,
        linux_evdev: 17,
    }, // W
    KeyMapping {
        usb_hid: 0x1B,
        win_scancode: 0x2D,
        win_extended: false,
        mac_keycode: 0x07,
        linux_evdev: 45,
    }, // X
    KeyMapping {
        usb_hid: 0x1C,
        win_scancode: 0x15,
        win_extended: false,
        mac_keycode: 0x10,
        linux_evdev: 21,
    }, // Y
    KeyMapping {
        usb_hid: 0x1D,
        win_scancode: 0x2C,
        win_extended: false,
        mac_keycode: 0x06,
        linux_evdev: 44,
    }, // Z
    // Digits 1-9, 0
    KeyMapping {
        usb_hid: 0x1E,
        win_scancode: 0x02,
        win_extended: false,
        mac_keycode: 0x12,
        linux_evdev: 2,
    },
    KeyMapping {
        usb_hid: 0x1F,
        win_scancode: 0x03,
        win_extended: false,
        mac_keycode: 0x13,
        linux_evdev: 3,
    },
    KeyMapping {
        usb_hid: 0x20,
        win_scancode: 0x04,
        win_extended: false,
        mac_keycode: 0x14,
        linux_evdev: 4,
    },
    KeyMapping {
        usb_hid: 0x21,
        win_scancode: 0x05,
        win_extended: false,
        mac_keycode: 0x15,
        linux_evdev: 5,
    },
    KeyMapping {
        usb_hid: 0x22,
        win_scancode: 0x06,
        win_extended: false,
        mac_keycode: 0x17,
        linux_evdev: 6,
    },
    KeyMapping {
        usb_hid: 0x23,
        win_scancode: 0x07,
        win_extended: false,
        mac_keycode: 0x16,
        linux_evdev: 7,
    },
    KeyMapping {
        usb_hid: 0x24,
        win_scancode: 0x08,
        win_extended: false,
        mac_keycode: 0x1A,
        linux_evdev: 8,
    },
    KeyMapping {
        usb_hid: 0x25,
        win_scancode: 0x09,
        win_extended: false,
        mac_keycode: 0x1C,
        linux_evdev: 9,
    },
    KeyMapping {
        usb_hid: 0x26,
        win_scancode: 0x0A,
        win_extended: false,
        mac_keycode: 0x19,
        linux_evdev: 10,
    },
    KeyMapping {
        usb_hid: 0x27,
        win_scancode: 0x0B,
        win_extended: false,
        mac_keycode: 0x1D,
        linux_evdev: 11,
    },
    // Enter, Escape, Backspace, Tab, Space
    KeyMapping {
        usb_hid: 0x28,
        win_scancode: 0x1C,
        win_extended: false,
        mac_keycode: 0x24,
        linux_evdev: 28,
    },
    KeyMapping {
        usb_hid: 0x29,
        win_scancode: 0x01,
        win_extended: false,
        mac_keycode: 0x35,
        linux_evdev: 1,
    },
    KeyMapping {
        usb_hid: 0x2A,
        win_scancode: 0x0E,
        win_extended: false,
        mac_keycode: 0x33,
        linux_evdev: 14,
    },
    KeyMapping {
        usb_hid: 0x2B,
        win_scancode: 0x0F,
        win_extended: false,
        mac_keycode: 0x30,
        linux_evdev: 15,
    },
    KeyMapping {
        usb_hid: 0x2C,
        win_scancode: 0x39,
        win_extended: false,
        mac_keycode: 0x31,
        linux_evdev: 57,
    },
    // Semicolon / Spanish Ñ (HID 0x33 -> scancode 0x27)
    KeyMapping {
        usb_hid: 0x33,
        win_scancode: 0x27,
        win_extended: false,
        mac_keycode: 0x29,
        linux_evdev: 39,
    },
    // F1-F12
    KeyMapping {
        usb_hid: 0x3A,
        win_scancode: 0x3B,
        win_extended: false,
        mac_keycode: 0x7A,
        linux_evdev: 59,
    },
    KeyMapping {
        usb_hid: 0x3B,
        win_scancode: 0x3C,
        win_extended: false,
        mac_keycode: 0x78,
        linux_evdev: 60,
    },
    KeyMapping {
        usb_hid: 0x3C,
        win_scancode: 0x3D,
        win_extended: false,
        mac_keycode: 0x63,
        linux_evdev: 61,
    },
    KeyMapping {
        usb_hid: 0x3D,
        win_scancode: 0x3E,
        win_extended: false,
        mac_keycode: 0x76,
        linux_evdev: 62,
    },
    KeyMapping {
        usb_hid: 0x3E,
        win_scancode: 0x3F,
        win_extended: false,
        mac_keycode: 0x60,
        linux_evdev: 63,
    },
    KeyMapping {
        usb_hid: 0x3F,
        win_scancode: 0x40,
        win_extended: false,
        mac_keycode: 0x61,
        linux_evdev: 64,
    },
    KeyMapping {
        usb_hid: 0x40,
        win_scancode: 0x41,
        win_extended: false,
        mac_keycode: 0x62,
        linux_evdev: 65,
    },
    KeyMapping {
        usb_hid: 0x41,
        win_scancode: 0x42,
        win_extended: false,
        mac_keycode: 0x64,
        linux_evdev: 66,
    },
    KeyMapping {
        usb_hid: 0x42,
        win_scancode: 0x43,
        win_extended: false,
        mac_keycode: 0x65,
        linux_evdev: 67,
    },
    KeyMapping {
        usb_hid: 0x43,
        win_scancode: 0x44,
        win_extended: false,
        mac_keycode: 0x6D,
        linux_evdev: 68,
    },
    KeyMapping {
        usb_hid: 0x44,
        win_scancode: 0x57,
        win_extended: false,
        mac_keycode: 0x67,
        linux_evdev: 87,
    },
    KeyMapping {
        usb_hid: 0x45,
        win_scancode: 0x58,
        win_extended: false,
        mac_keycode: 0x6F,
        linux_evdev: 88,
    },
    // Navigation & Arrows (extended on Windows)
    KeyMapping {
        usb_hid: 0x4C,
        win_scancode: 0x53,
        win_extended: true,
        mac_keycode: 0x75,
        linux_evdev: 111,
    }, // Delete
    KeyMapping {
        usb_hid: 0x4F,
        win_scancode: 0x4D,
        win_extended: true,
        mac_keycode: 0x7C,
        linux_evdev: 106,
    }, // Right
    KeyMapping {
        usb_hid: 0x50,
        win_scancode: 0x4B,
        win_extended: true,
        mac_keycode: 0x7B,
        linux_evdev: 105,
    }, // Left
    KeyMapping {
        usb_hid: 0x51,
        win_scancode: 0x50,
        win_extended: true,
        mac_keycode: 0x7D,
        linux_evdev: 108,
    }, // Down
    KeyMapping {
        usb_hid: 0x52,
        win_scancode: 0x48,
        win_extended: true,
        mac_keycode: 0x7E,
        linux_evdev: 103,
    }, // Up
    // Modifiers (LCtrl, LShift, LAlt, LGui, RCtrl, RShift, RAlt/AltGr, RGui)
    KeyMapping {
        usb_hid: 0xE0,
        win_scancode: 0x1D,
        win_extended: false,
        mac_keycode: 0x3B,
        linux_evdev: 29,
    },
    KeyMapping {
        usb_hid: 0xE1,
        win_scancode: 0x2A,
        win_extended: false,
        mac_keycode: 0x38,
        linux_evdev: 42,
    },
    KeyMapping {
        usb_hid: 0xE2,
        win_scancode: 0x38,
        win_extended: false,
        mac_keycode: 0x3A,
        linux_evdev: 56,
    },
    KeyMapping {
        usb_hid: 0xE3,
        win_scancode: 0x5B,
        win_extended: true,
        mac_keycode: 0x37,
        linux_evdev: 125,
    },
    KeyMapping {
        usb_hid: 0xE4,
        win_scancode: 0x1D,
        win_extended: true,
        mac_keycode: 0x3E,
        linux_evdev: 97,
    },
    KeyMapping {
        usb_hid: 0xE5,
        win_scancode: 0x36,
        win_extended: false,
        mac_keycode: 0x3C,
        linux_evdev: 54,
    },
    KeyMapping {
        usb_hid: 0xE6,
        win_scancode: 0x38,
        win_extended: true,
        mac_keycode: 0x3D,
        linux_evdev: 100,
    }, // AltGr
    KeyMapping {
        usb_hid: 0xE7,
        win_scancode: 0x5C,
        win_extended: true,
        mac_keycode: 0x36,
        linux_evdev: 126,
    },
];

pub fn by_usb_hid(hid: u16) -> Option<KeyMapping> {
    KEYMAP.iter().copied().find(|k| k.usb_hid == hid)
}

pub fn by_win_scancode(scancode: u16, extended: bool) -> Option<KeyMapping> {
    KEYMAP
        .iter()
        .copied()
        .find(|k| k.win_scancode == scancode && k.win_extended == extended)
}

pub fn by_mac_keycode(mac: u16) -> Option<KeyMapping> {
    KEYMAP.iter().copied().find(|k| k.mac_keycode == mac)
}

pub fn by_linux_evdev(evdev: u16) -> Option<KeyMapping> {
    KEYMAP.iter().copied().find(|k| k.linux_evdev == evdev)
}
