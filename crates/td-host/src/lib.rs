//! Host-side video streaming session orchestrator (Task 3.8).

use std::time::{Duration, Instant};

use anyhow::Result;
use td_capture::ScreenCapturer;
use td_codec::VideoEncoder;
use td_transport::{fragment_video_frame, FLAG_KEYFRAME};
use tracing::debug;

#[derive(Debug, Clone, Default)]
pub struct HostStreamStats {
    pub frames_sent: u64,
    pub datagrams_sent: u64,
    pub bytes_sent: u64,
    pub avg_capture_ms: f64,
    pub avg_encode_ms: f64,
}

/// Stream `max_frames` (or until connection closes if `None`) from `capturer` + `encoder`
/// over QUIC unreliable datagrams.
pub async fn run_host_video_loop(
    conn: quinn::Connection,
    capturer: &mut dyn ScreenCapturer,
    encoder: &mut dyn VideoEncoder,
    target_fps: u32,
    max_frames: Option<u64>,
) -> Result<HostStreamStats> {
    let frame_interval = Duration::from_secs_f64(1.0 / target_fps.max(1) as f64);
    let max_dgram = conn.max_datagram_size().unwrap_or(1150).min(1200);
    let mut stats = HostStreamStats::default();
    let mut total_cap_us = 0u64;
    let mut total_enc_us = 0u64;
    let mut frame_id = 0u16;

    loop {
        if let Some(limit) = max_frames {
            if stats.frames_sent >= limit {
                break;
            }
        }
        if conn.close_reason().is_some() {
            break;
        }

        let t_cap = Instant::now();
        let maybe_frame = capturer.next_frame(frame_interval)?;
        let cap_us = t_cap.elapsed().as_micros() as u64;

        let Some(frame) = maybe_frame else {
            tokio::time::sleep(Duration::from_millis(2)).await;
            continue;
        };

        let force_idr = stats.frames_sent == 0;
        let t_enc = Instant::now();
        let chunks = encoder.encode(&frame, force_idr)?;
        let enc_us = t_enc.elapsed().as_micros() as u64;

        total_cap_us += cap_us;
        total_enc_us += enc_us;

        for chunk in chunks {
            let flags = if chunk.is_keyframe { FLAG_KEYFRAME } else { 0 };
            let frags = fragment_video_frame(
                frame_id,
                chunk.capture_ts_us as u32,
                flags,
                &chunk.data,
                max_dgram,
            )?;
            for dgram in frags {
                let len = dgram.len() as u64;
                conn.send_datagram(dgram)?;
                stats.datagrams_sent += 1;
                stats.bytes_sent += len;
            }
            frame_id = frame_id.wrapping_add(1);
            stats.frames_sent += 1;
        }

        debug!(
            frames = stats.frames_sent,
            cap_us, enc_us, "Host emitted video frame"
        );
    }

    if stats.frames_sent > 0 {
        stats.avg_capture_ms = (total_cap_us as f64 / stats.frames_sent as f64) / 1000.0;
        stats.avg_encode_ms = (total_enc_us as f64 / stats.frames_sent as f64) / 1000.0;
    }

    Ok(stats)
}
