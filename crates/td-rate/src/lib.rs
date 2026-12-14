//! Adaptive bitrate controller (simplified GCC), quality presets, DERP auto-downshift,
//! Reed-Solomon FEC, and zero-allocation hot-path buffer pool (Phase 8).

pub mod fec;

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use td_discovery::RouteKind;

pub use fec::{
    adaptive_parity_ratio, decode_fec_shards, encode_fec_shards, should_use_nack, FecError,
    FecResult,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityProfile {
    Speed,
    Balanced,
    Best,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileTargets {
    pub initial_kbps: u32,
    pub min_kbps: u32,
    pub max_kbps: u32,
    pub target_fps: u32,
    pub prefer_hevc: bool,
    pub allow_yuv444: bool,
}

impl QualityProfile {
    /// Preset parameters from Section 9.4 (LAN gigabit allows up to 150 Mbps).
    pub fn targets(self, is_lan_gigabit: bool) -> ProfileTargets {
        let lan_cap = if is_lan_gigabit { 150_000 } else { 100_000 };
        match self {
            Self::Speed => ProfileTargets {
                initial_kbps: 6_000,
                min_kbps: 1_000,
                max_kbps: 20_000,
                target_fps: 60,
                prefer_hevc: false,
                allow_yuv444: false,
            },
            Self::Balanced => ProfileTargets {
                initial_kbps: 10_000,
                min_kbps: 1_500,
                max_kbps: 40_000,
                target_fps: 60,
                prefer_hevc: true,
                allow_yuv444: false,
            },
            Self::Best => ProfileTargets {
                initial_kbps: 20_000,
                min_kbps: 3_000,
                max_kbps: lan_cap,
                target_fps: 60,
                prefer_hevc: true,
                allow_yuv444: true,
            },
            Self::Custom => ProfileTargets {
                initial_kbps: 12_000,
                min_kbps: 1_000,
                max_kbps: lan_cap,
                target_fps: 60,
                prefer_hevc: true,
                allow_yuv444: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetworkFeedback {
    pub loss_rate: f32,
    pub rtt_ms: f32,
    pub one_way_delay_delta_ms: f32,
    pub route: RouteKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateDecision {
    pub bitrate_kbps: u32,
    pub target_fps: u32,
    pub resolution_scale_pct: u8,
    pub fec_parity_ratio: f32,
    pub use_nack: bool,
    pub derp_warning: bool,
}

/// Simplified GCC bitrate controller per Section 9.6.
pub struct RateController {
    profile: QualityProfile,
    targets: ProfileTargets,
    current_kbps: u32,
    ticks_since_increase: u32,
}

impl RateController {
    pub fn new(profile: QualityProfile, is_lan_gigabit: bool) -> Self {
        let targets = profile.targets(is_lan_gigabit);
        Self {
            profile,
            targets,
            current_kbps: targets.initial_kbps,
            ticks_since_increase: 0,
        }
    }

    pub fn set_profile(&mut self, profile: QualityProfile, is_lan_gigabit: bool) {
        self.profile = profile;
        self.targets = profile.targets(is_lan_gigabit);
        self.current_kbps = self
            .current_kbps
            .clamp(self.targets.min_kbps, self.targets.max_kbps);
    }

    /// Update rate decision on each 100 ms `ReceiverReport` tick.
    pub fn on_report(&mut self, fb: NetworkFeedback) -> RateDecision {
        let derp_warning = fb.route == RouteKind::TailscaleDerp;
        if derp_warning && self.profile != QualityProfile::Speed {
            self.set_profile(QualityProfile::Speed, false);
        }

        if fb.loss_rate > 0.10 {
            self.current_kbps = ((self.current_kbps as f32) * 0.70) as u32;
            self.ticks_since_increase = 0;
        } else if fb.one_way_delay_delta_ms > 2.0 {
            self.current_kbps = ((self.current_kbps as f32) * 0.85) as u32;
            self.ticks_since_increase = 0;
        } else if fb.loss_rate < 0.02 {
            self.ticks_since_increase += 1;
            // Increase every 200 ms (2 ticks of 100 ms) by +5%
            if self.ticks_since_increase >= 2 {
                self.current_kbps = ((self.current_kbps as f32) * 1.05).ceil() as u32;
                self.ticks_since_increase = 0;
            }
        }

        self.current_kbps = self
            .current_kbps
            .clamp(self.targets.min_kbps, self.targets.max_kbps);

        // Step down FPS (60 -> 30) before scaling down resolution (100% -> 75% -> 50%)
        let (target_fps, resolution_scale_pct) = if self.current_kbps < 1_800 {
            (30, 50)
        } else if self.current_kbps < 2_800 {
            (30, 75)
        } else if self.current_kbps < 4_000 {
            (30, 100)
        } else {
            (self.targets.target_fps, 100)
        };

        RateDecision {
            bitrate_kbps: self.current_kbps,
            target_fps,
            resolution_scale_pct,
            fec_parity_ratio: adaptive_parity_ratio(fb.loss_rate),
            use_nack: should_use_nack(fb.rtt_ms),
            derp_warning,
        }
    }
}

/// Reusable byte-buffer pool to eliminate per-frame heap allocations on the hot path (Task 8.6).
#[derive(Debug)]
pub struct BufferPool {
    max_pooled: usize,
    default_cap: usize,
    pool: VecDeque<Vec<u8>>,
}

impl BufferPool {
    pub fn new(max_pooled: usize, default_cap: usize) -> Self {
        Self {
            max_pooled: max_pooled.max(1),
            default_cap,
            pool: VecDeque::with_capacity(max_pooled),
        }
    }

    pub fn acquire(&mut self) -> Vec<u8> {
        match self.pool.pop_front() {
            Some(mut buf) => {
                buf.clear();
                buf
            }
            None => Vec::with_capacity(self.default_cap),
        }
    }

    pub fn release(&mut self, mut buf: Vec<u8>) {
        if self.pool.len() < self.max_pooled {
            buf.clear();
            self.pool.push_back(buf);
        }
    }

    pub fn pooled_count(&self) -> usize {
        self.pool.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcc_controller_backs_off_under_loss_and_converges_cleanly() {
        let mut rc = RateController::new(QualityProfile::Balanced, false);

        // Severe loss (15%) drops bitrate by 30%
        let d1 = rc.on_report(NetworkFeedback {
            loss_rate: 0.15,
            rtt_ms: 15.0,
            one_way_delay_delta_ms: 0.0,
            route: RouteKind::TailscaleDirect,
        });
        assert_eq!(d1.bitrate_kbps, 7_000);
        assert_eq!(d1.fec_parity_ratio, 0.20);
        assert!(d1.use_nack);

        // Delay gradient (> 2ms/100ms) drops bitrate by 15%
        let d2 = rc.on_report(NetworkFeedback {
            loss_rate: 0.0,
            rtt_ms: 40.0,
            one_way_delay_delta_ms: 3.5,
            route: RouteKind::TailscaleDirect,
        });
        assert_eq!(d2.bitrate_kbps, 5_950);
        assert!(!d2.use_nack);

        // Stable low-loss ticks ramp smoothly up to max without overshoot
        let mut last = d2.bitrate_kbps;
        for _ in 0..100 {
            let d = rc.on_report(NetworkFeedback {
                loss_rate: 0.0,
                rtt_ms: 10.0,
                one_way_delay_delta_ms: 0.1,
                route: RouteKind::LanDirect,
            });
            assert!(d.bitrate_kbps >= last);
            assert!(d.bitrate_kbps <= 40_000);
            last = d.bitrate_kbps;
        }
        assert_eq!(last, 40_000);
    }

    #[test]
    fn derp_route_automatically_switches_to_speed_profile() {
        let mut rc = RateController::new(QualityProfile::Best, false);
        let d = rc.on_report(NetworkFeedback {
            loss_rate: 0.0,
            rtt_ms: 55.0,
            one_way_delay_delta_ms: 0.0,
            route: RouteKind::TailscaleDerp,
        });
        assert!(d.derp_warning);
        assert!(d.bitrate_kbps <= 20_000);
    }

    #[test]
    fn reed_solomon_fec_recovers_lost_video_shards() {
        let data: Vec<Vec<u8>> = (0..10).map(|i| vec![(i * 17 + 3) as u8; 1024]).collect();
        let encoded = encode_fec_shards(&data, 2).expect("encode");
        assert_eq!(encoded.len(), 12);

        // Drop 2 data shards (16.7% packet loss)
        let mut received: Vec<Option<Vec<u8>>> = encoded.into_iter().map(Some).collect();
        received[2] = None;
        received[7] = None;

        let recovered = decode_fec_shards(received, 10, 2).expect("reconstruct");
        assert_eq!(recovered, data);
    }

    #[test]
    fn buffer_pool_reuses_capacity_without_reallocating() {
        let mut pool = BufferPool::new(4, 4096);
        let mut b = pool.acquire();
        b.extend_from_slice(&[1u8; 512]);
        let ptr = b.as_ptr();
        pool.release(b);
        assert_eq!(pool.pooled_count(), 1);
        let b2 = pool.acquire();
        assert_eq!(b2.len(), 0);
        assert_eq!(b2.as_ptr(), ptr);
    }
}
