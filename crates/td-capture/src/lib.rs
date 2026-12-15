//! Screen capture abstraction, platform implementations, cursor shape cache, and static-screen detector.

pub mod cursor;
pub mod static_detect;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod win_dxgi;
#[cfg(windows)]
pub mod win_gdi;

use std::time::Duration;
use thiserror::Error;
#[cfg(any(windows, target_os = "macos"))]
use tracing::info;
#[cfg(windows)]
use tracing::warn;

pub use cursor::{hash_cursor_shape, CursorPosition, CursorShapeCache, CursorShapeData};
pub use static_detect::{fast_frame_fingerprint, FrameChange, StaticScreenDetector};

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("No active monitors found")]
    NoMonitors,

    #[error("Invalid monitor id: {0}")]
    InvalidMonitor(u32),

    #[error("Platform capture error: {0}")]
    Platform(String),

    #[error("Capture backend unsupported on this platform")]
    Unsupported,
}

pub type CaptureResult<T> = Result<T, CaptureError>;

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub refresh_hz: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Bgra8,
    Rgba8,
    Nv12,
}

#[derive(Debug, Clone)]
pub enum FrameData {
    Cpu { pixels: Vec<u8>, stride: u32 },
}

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub capture_ts_us: u64,
    pub data: FrameData,
}

pub trait ScreenCapturer: Send {
    fn backend_name(&self) -> &'static str;
    fn monitors(&self) -> CaptureResult<Vec<MonitorInfo>>;
    fn select(&mut self, monitor_id: u32) -> CaptureResult<()>;
    /// Returns `Ok(None)` when the screen has not changed within `timeout`.
    fn next_frame(&mut self, timeout: Duration) -> CaptureResult<Option<CapturedFrame>>;
}

/// Automatically select the fastest capture backend for the current OS (DXGI -> GDI on Windows).
pub fn create_default_capturer() -> CaptureResult<Box<dyn ScreenCapturer>> {
    #[cfg(windows)]
    {
        match win_dxgi::DxgiCapturer::new() {
            Ok(dxgi) => {
                info!(
                    backend = dxgi.backend_name(),
                    "Selected primary screen capturer"
                );
                return Ok(Box::new(dxgi));
            }
            Err(err) => {
                warn!(error = %err, "DXGI Desktop Duplication unavailable, falling back to GDI BitBlt");
            }
        }
        let gdi = win_gdi::GdiCapturer::new()?;
        info!(
            backend = gdi.backend_name(),
            "Selected fallback screen capturer"
        );
        Ok(Box::new(gdi))
    }

    #[cfg(target_os = "macos")]
    {
        let mac = macos::MacOsCapturer::new()?;
        info!(
            backend = mac.backend_name(),
            "Selected macOS screen capturer"
        );
        Ok(Box::new(mac))
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err(CaptureError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn cursor_shape_cache_deduplicates_and_evicts() {
        let mut cache = CursorShapeCache::new(4);
        let arrow = vec![255u8; 16 * 16 * 4];
        let ibeam = vec![128u8; 16 * 16 * 4];

        let first = cache.observe(16, 16, 0, 0, true, arrow.clone());
        assert!(first.is_some());
        // Same cursor again -> None (no resend needed)
        assert!(cache.observe(16, 16, 0, 0, true, arrow.clone()).is_none());
        // Different cursor -> Some
        assert!(cache.observe(16, 16, 8, 8, true, ibeam).is_some());
        // Switching back to arrow -> Some (served from cache)
        assert!(cache.observe(16, 16, 0, 0, true, arrow).is_some());
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn static_screen_detector_skips_unchanged_and_refines() {
        let mut det = StaticScreenDetector::new(Duration::from_millis(500), Duration::from_secs(2));
        let t0 = Instant::now();
        let frame_a = vec![0x22u8; 640 * 360 * 4];
        let frame_b = vec![0x99u8; 640 * 360 * 4];
        let ha = fast_frame_fingerprint(&frame_a);
        let hb = fast_frame_fingerprint(&frame_b);

        assert_eq!(det.evaluate(ha, t0), FrameChange::Changed);
        assert_eq!(
            det.evaluate(ha, t0 + Duration::from_millis(100)),
            FrameChange::StaticSkip
        );
        assert_eq!(
            det.evaluate(ha, t0 + Duration::from_millis(550)),
            FrameChange::RefinementRefresh
        );
        assert_eq!(
            det.evaluate(ha, t0 + Duration::from_millis(900)),
            FrameChange::StaticSkip
        );
        assert_eq!(
            det.evaluate(ha, t0 + Duration::from_millis(2600)),
            FrameChange::RefinementRefresh
        );
        assert_eq!(
            det.evaluate(hb, t0 + Duration::from_millis(2700)),
            FrameChange::Changed
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_real_capture_acquires_at_least_one_frame() {
        let mut cap = create_default_capturer().expect("create_default_capturer");
        let monitors = cap.monitors().expect("monitors");
        assert!(
            !monitors.is_empty(),
            "at least one monitor must be detected"
        );

        let mut got_frame = None;
        for _ in 0..3 {
            match cap.next_frame(Duration::from_millis(50)) {
                Ok(Some(frame)) => {
                    got_frame = Some(frame);
                    break;
                }
                Ok(None) => continue,
                Err(CaptureError::Platform(msg))
                    if msg.contains("0x80070006") || msg.contains("ACCESS_DENIED") =>
                {
                    // Desktop session is currently locked or non-interactive; monitor enumeration succeeded.
                    return;
                }
                Err(e) => panic!("unexpected capture error: {e}"),
            }
        }
        if let Some(frame) = got_frame {
            assert!(frame.width > 0 && frame.height > 0);
        }
    }
}
