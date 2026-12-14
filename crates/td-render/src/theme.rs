//! Design tokens exported to Rust for native rendering (Section 13.7).
//! Must stay strictly synchronized with `apps/desktop/src/styles/tokens.css`.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    pub const fn from_hex(hex: u32, a: f32) -> Self {
        let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
        let b = (hex & 0xFF) as f32 / 255.0;
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeTokens {
    pub bg_base: RgbaColor,
    pub bg_surface: RgbaColor,
    pub bg_elevated: RgbaColor,
    pub bg_overlay: RgbaColor,
    pub border_subtle: RgbaColor,
    pub border_strong: RgbaColor,
    pub text_primary: RgbaColor,
    pub text_secondary: RgbaColor,
    pub brand: RgbaColor,
    pub accent: RgbaColor,
    pub success: RgbaColor,
    pub warning: RgbaColor,
    pub danger: RgbaColor,
    pub info: RgbaColor,
}

impl ThemeTokens {
    pub const fn dark() -> Self {
        Self {
            bg_base: RgbaColor::from_hex(0x0B0E14, 1.0),
            bg_surface: RgbaColor::from_hex(0x121722, 1.0),
            bg_elevated: RgbaColor::from_hex(0x1A2030, 1.0),
            bg_overlay: RgbaColor::from_hex(0x0B0E14, 0.72),
            border_subtle: RgbaColor::from_hex(0x232B3D, 1.0),
            border_strong: RgbaColor::from_hex(0x2F3A52, 1.0),
            text_primary: RgbaColor::from_hex(0xE8ECF4, 1.0),
            text_secondary: RgbaColor::from_hex(0xA3ADC2, 1.0),
            brand: RgbaColor::from_hex(0x2DD4BF, 1.0),
            accent: RgbaColor::from_hex(0x7C5CFF, 1.0),
            success: RgbaColor::from_hex(0x22C55E, 1.0),
            warning: RgbaColor::from_hex(0xF5B544, 1.0),
            danger: RgbaColor::from_hex(0xF05252, 1.0),
            info: RgbaColor::from_hex(0x3B9EFF, 1.0),
        }
    }

    pub const fn light() -> Self {
        Self {
            bg_base: RgbaColor::from_hex(0xF6F8FB, 1.0),
            bg_surface: RgbaColor::from_hex(0xFFFFFF, 1.0),
            bg_elevated: RgbaColor::from_hex(0xFFFFFF, 1.0),
            bg_overlay: RgbaColor::from_hex(0xFFFFFF, 0.78),
            border_subtle: RgbaColor::from_hex(0xE2E7F0, 1.0),
            border_strong: RgbaColor::from_hex(0xCBD3E1, 1.0),
            text_primary: RgbaColor::from_hex(0x0E1320, 1.0),
            text_secondary: RgbaColor::from_hex(0x4B5568, 1.0),
            brand: RgbaColor::from_hex(0x0D9488, 1.0),
            accent: RgbaColor::from_hex(0x6D4AFF, 1.0),
            success: RgbaColor::from_hex(0x16A34A, 1.0),
            warning: RgbaColor::from_hex(0xD97706, 1.0),
            danger: RgbaColor::from_hex(0xDC2626, 1.0),
            info: RgbaColor::from_hex(0x2563EB, 1.0),
        }
    }
}
