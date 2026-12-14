//! Native renderer primitives: theme tokens, NV12->RGB WGSL shader, scaling, present modes,
//! and per-stage latency overlay metrics (Tasks 3.7 & 3.9).

pub mod theme;

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use td_codec::{nv12_to_rgba, YuvNv12};

pub use theme::{RgbaColor, ThemeTokens};

/// Embedded WGSL shader source for wgpu NV12 -> RGB BT.709 presentation.
pub const NV12_WGSL_SHADER: &str = include_str!("nv12.wgsl");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScalingMode {
    #[default]
    Fit,
    Original,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PresentPreference {
    #[default]
    MailboxOrImmediate,
    Immediate,
    VsyncFifo,
}

/// Compute normalized viewport rectangle `(x, y, w, h)` in pixels for the given scaling mode.
pub fn compute_viewport(
    src_w: u32,
    src_h: u32,
    win_w: u32,
    win_h: u32,
    mode: ScalingMode,
) -> (f32, f32, f32, f32) {
    let sw = src_w.max(1) as f32;
    let sh = src_h.max(1) as f32;
    let ww = win_w.max(1) as f32;
    let wh = win_h.max(1) as f32;

    match mode {
        ScalingMode::Stretch => (0.0, 0.0, ww, wh),
        ScalingMode::Original => {
            let x = ((ww - sw) * 0.5).max(0.0);
            let y = ((wh - sh) * 0.5).max(0.0);
            (x, y, sw.min(ww), sh.min(wh))
        }
        ScalingMode::Fit => {
            let scale = (ww / sw).min(wh / sh);
            let rw = sw * scale;
            let rh = sh * scale;
            ((ww - rw) * 0.5, (wh - rh) * 0.5, rw, rh)
        }
    }
}

/// Per-stage latency telemetry for the session metrics overlay (Task 3.9 / Section 13.9.4).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StageMetrics {
    pub fps: f32,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub encoder: String,
    pub bitrate_mbps: f32,
    pub rtt_ms: f32,
    pub loss_pct: f32,
    pub capture_ms: f32,
    pub encode_ms: f32,
    pub network_ms: f32,
    pub decode_ms: f32,
    pub render_ms: f32,
    pub rtt_history_ms: VecDeque<f32>,
}

impl StageMetrics {
    pub fn total_latency_ms(&self) -> f32 {
        self.capture_ms + self.encode_ms + self.network_ms + self.decode_ms + self.render_ms
    }

    pub fn push_rtt(&mut self, rtt_ms: f32) {
        self.rtt_ms = rtt_ms;
        if self.rtt_history_ms.len() >= 30 {
            self.rtt_history_ms.pop_front();
        }
        self.rtt_history_ms.push_back(rtt_ms);
    }
}

/// Offscreen software presenter used in headless tests to validate NV12 -> RGBA output.
pub fn render_nv12_offscreen(frame: &YuvNv12) -> Vec<u8> {
    nv12_to_rgba(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use td_codec::bgra_to_nv12;

    #[test]
    fn viewport_fit_preserves_aspect_ratio() {
        let (x, y, w, h) = compute_viewport(1920, 1080, 1200, 800, ScalingMode::Fit);
        assert!((w - 1200.0).abs() < 0.01);
        assert!((h - 675.0).abs() < 0.01);
        assert!((x - 0.0).abs() < 0.01);
        assert!((y - 62.5).abs() < 0.01);
    }

    #[test]
    fn offscreen_nv12_render_matches_known_frame() {
        let mut bgra = vec![0u8; 8 * 8 * 4];
        for px in bgra.as_chunks_mut::<4>().0 {
            px[0] = 255; // B
            px[1] = 0; // G
            px[2] = 0; // R
            px[3] = 255;
        }
        let nv12 = bgra_to_nv12(&bgra, 8, 8, 32);
        let rgba = render_nv12_offscreen(&nv12);
        assert_eq!(rgba.len(), 8 * 8 * 4);
        assert!(rgba[0] < 10 && rgba[1] < 10 && rgba[2] > 240);
        assert!(NV12_WGSL_SHADER.contains("fs_main"));
    }

    #[test]
    fn stage_metrics_sums_and_caps_rtt_history() {
        let mut m = StageMetrics {
            capture_ms: 1.5,
            encode_ms: 3.2,
            network_ms: 0.8,
            decode_ms: 2.1,
            render_ms: 1.4,
            ..Default::default()
        };
        assert!((m.total_latency_ms() - 9.0).abs() < 0.01);
        for i in 0..40 {
            m.push_rtt(i as f32);
        }
        assert_eq!(m.rtt_history_ms.len(), 30);
    }
}
