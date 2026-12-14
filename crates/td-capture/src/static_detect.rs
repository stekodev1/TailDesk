//! Static-screen detector (Task 2.7): skips encoding unchanged frames and schedules periodic quality refinement.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameChange {
    Changed,
    StaticSkip,
    RefinementRefresh,
}

/// Fast sampled hash over BGRA/RGBA CPU frames to detect unchanged screens.
pub fn fast_frame_fingerprint(pixels: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    // Sample every 64th byte (still >30k samples for 1080p) for sub-0.1ms speed.
    let step = (pixels.len() / 16_384).max(1);
    let mut i = 0;
    while i < pixels.len() {
        h ^= pixels[i] as u64;
        h = h.wrapping_mul(prime);
        i += step;
    }
    h ^= pixels.len() as u64;
    h
}

pub struct StaticScreenDetector {
    last_hash: Option<u64>,
    last_change_at: Option<Instant>,
    last_refresh_at: Option<Instant>,
    refinement_delay: Duration,
    periodic_refresh: Duration,
    refined_since_change: bool,
}

impl Default for StaticScreenDetector {
    fn default() -> Self {
        Self::new(Duration::from_millis(500), Duration::from_secs(2))
    }
}

impl StaticScreenDetector {
    pub fn new(refinement_delay: Duration, periodic_refresh: Duration) -> Self {
        Self {
            last_hash: None,
            last_change_at: None,
            last_refresh_at: None,
            refinement_delay,
            periodic_refresh,
            refined_since_change: false,
        }
    }

    pub fn evaluate(&mut self, frame_hash: u64, now: Instant) -> FrameChange {
        if self.last_hash != Some(frame_hash) {
            self.last_hash = Some(frame_hash);
            self.last_change_at = Some(now);
            self.last_refresh_at = Some(now);
            self.refined_since_change = false;
            return FrameChange::Changed;
        }

        if !self.refined_since_change {
            if let Some(changed) = self.last_change_at {
                if now.duration_since(changed) >= self.refinement_delay {
                    self.refined_since_change = true;
                    self.last_refresh_at = Some(now);
                    return FrameChange::RefinementRefresh;
                }
            }
        } else if let Some(refreshed) = self.last_refresh_at {
            if now.duration_since(refreshed) >= self.periodic_refresh {
                self.last_refresh_at = Some(now);
                return FrameChange::RefinementRefresh;
            }
        }

        FrameChange::StaticSkip
    }
}
