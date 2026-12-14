//! Synthetic video source and test utilities for headless / loopback integration tests (Task 2.1).

use std::time::{Duration, Instant};

use td_capture::{
    fast_frame_fingerprint, CaptureError, CaptureResult, CapturedFrame, FrameChange, FrameData,
    MonitorInfo, PixelFormat, ScreenCapturer, StaticScreenDetector,
};

/// Deterministic synthetic screen capturer that generates an animated BGRA color-bar + moving-block
/// test pattern with embedded frame counter and optional static-screen simulation.
pub struct SyntheticCapturer {
    width: u32,
    height: u32,
    fps: u32,
    frame_seq: u64,
    static_mode: bool,
    started_at: Instant,
    detector: StaticScreenDetector,
    last_buf: Vec<u8>,
}

impl SyntheticCapturer {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        Self {
            width,
            height,
            fps: fps.max(1),
            frame_seq: 0,
            static_mode: false,
            started_at: Instant::now(),
            detector: StaticScreenDetector::default(),
            last_buf: Vec::new(),
        }
    }

    pub fn set_static_mode(&mut self, is_static: bool) {
        self.static_mode = is_static;
    }

    /// Generate a deterministic BGRA8 frame for sequence number `seq`.
    pub fn render_pattern(&self, seq: u64) -> Vec<u8> {
        let w = self.width as usize;
        let h = self.height as usize;
        let mut buf = vec![0u8; w * h * 4];
        let bar_x = ((seq * 8) as usize) % w.max(1);

        for y in 0..h {
            let g = ((y * 255) / h.max(1)) as u8;
            for x in 0..w {
                let idx = (y * w + x) * 4;
                let b = ((x * 255) / w.max(1)) as u8;
                let r = if x.abs_diff(bar_x) < 24 {
                    255
                } else {
                    ((seq * 5) % 255) as u8
                };
                buf[idx] = b;
                buf[idx + 1] = g;
                buf[idx + 2] = r;
                buf[idx + 3] = 255;
            }
        }
        buf
    }
}

impl ScreenCapturer for SyntheticCapturer {
    fn backend_name(&self) -> &'static str {
        "synthetic-testkit"
    }

    fn monitors(&self) -> CaptureResult<Vec<MonitorInfo>> {
        Ok(vec![MonitorInfo {
            id: 0,
            name: "Synthetic-1".into(),
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
            scale: 1.0,
            refresh_hz: self.fps,
            primary: true,
        }])
    }

    fn select(&mut self, monitor_id: u32) -> CaptureResult<()> {
        if monitor_id == 0 {
            Ok(())
        } else {
            Err(CaptureError::InvalidMonitor(monitor_id))
        }
    }

    fn next_frame(&mut self, _timeout: Duration) -> CaptureResult<Option<CapturedFrame>> {
        let pixels = if self.static_mode && !self.last_buf.is_empty() {
            self.last_buf.clone()
        } else {
            self.frame_seq += 1;
            let p = self.render_pattern(self.frame_seq);
            self.last_buf = p.clone();
            p
        };

        let hash = fast_frame_fingerprint(&pixels);
        match self.detector.evaluate(hash, Instant::now()) {
            FrameChange::StaticSkip => Ok(None),
            FrameChange::Changed | FrameChange::RefinementRefresh => Ok(Some(CapturedFrame {
                seq: self.frame_seq,
                width: self.width,
                height: self.height,
                format: PixelFormat::Bgra8,
                capture_ts_us: self.started_at.elapsed().as_micros() as u64,
                data: FrameData::Cpu {
                    pixels,
                    stride: self.width * 4,
                },
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_capturer_emits_animated_frames_and_skips_when_static() {
        let mut cap = SyntheticCapturer::new(320, 180, 60);
        let f1 = cap
            .next_frame(Duration::from_millis(16))
            .unwrap()
            .expect("f1");
        let f2 = cap
            .next_frame(Duration::from_millis(16))
            .unwrap()
            .expect("f2");
        assert_eq!(f1.width, 320);
        assert_eq!(f2.seq, 2);

        cap.set_static_mode(true);
        let skipped = cap.next_frame(Duration::from_millis(16)).unwrap();
        assert!(skipped.is_none(), "static screen should return None");
    }
}
