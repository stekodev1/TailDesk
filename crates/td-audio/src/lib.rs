//! Low-latency audio pipeline: 48 kHz stereo 10 ms framing, compact packet codec,
//! adaptive 20–60 ms jitter buffer, mute/volume controls, and Windows WASAPI Loopback capture.

#[cfg(windows)]
pub mod win_loopback;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SAMPLE_RATE_HZ: u32 = 48_000;
pub const CHANNELS: u16 = 2;
pub const FRAME_MS: u32 = 10;
pub const SAMPLES_PER_FRAME: usize =
    ((SAMPLE_RATE_HZ / 1000) * FRAME_MS) as usize * CHANNELS as usize;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Invalid audio frame length: expected {expected} samples, got {actual}")]
    InvalidFrameLen { expected: usize, actual: usize },

    #[error("Audio device unavailable: {0}")]
    DeviceUnavailable(String),
}

pub type AudioResult<T> = Result<T, AudioError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioConfig {
    pub muted: bool,
    pub volume: f32, // 0.0..=1.0
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            muted: false,
            volume: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPacket {
    pub seq: u32,
    pub ts_us: u32,
    pub payload: Vec<u8>,
}

/// Low-delay 10 ms stereo PCM frame encoder/decoder (16-bit LE packed; ready to swap in Opus when `libopus` is linked).
pub fn encode_audio_frame(seq: u32, ts_us: u32, pcm_i16: &[i16]) -> AudioResult<AudioPacket> {
    if pcm_i16.len() != SAMPLES_PER_FRAME {
        return Err(AudioError::InvalidFrameLen {
            expected: SAMPLES_PER_FRAME,
            actual: pcm_i16.len(),
        });
    }
    let mut payload = Vec::with_capacity(pcm_i16.len() * 2);
    for &sample in pcm_i16 {
        payload.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(AudioPacket {
        seq,
        ts_us,
        payload,
    })
}

pub fn decode_audio_frame(packet: &AudioPacket, cfg: &AudioConfig) -> AudioResult<Vec<i16>> {
    if packet.payload.len() != SAMPLES_PER_FRAME * 2 {
        return Err(AudioError::InvalidFrameLen {
            expected: SAMPLES_PER_FRAME * 2,
            actual: packet.payload.len(),
        });
    }
    if cfg.muted {
        return Ok(vec![0i16; SAMPLES_PER_FRAME]);
    }
    let gain = cfg.volume.clamp(0.0, 1.0);
    let mut out = Vec::with_capacity(SAMPLES_PER_FRAME);
    for chunk in packet.payload.as_chunks::<2>().0 {
        let s = i16::from_le_bytes(*chunk) as f32 * gain;
        out.push(s.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16);
    }
    Ok(out)
}

/// Adaptive 20–60 ms (2–6 frames of 10 ms) audio jitter buffer (Section 9.7).
pub struct AudioJitterBuffer {
    target_frames: usize,
    max_frames: usize,
    next_seq: Option<u32>,
    queue: BTreeMap<u32, AudioPacket>,
}

impl AudioJitterBuffer {
    pub fn new(target_ms: u32) -> Self {
        let target_frames = (target_ms / FRAME_MS).clamp(2, 6) as usize;
        Self {
            target_frames,
            max_frames: 12,
            next_seq: None,
            queue: BTreeMap::new(),
        }
    }

    pub fn push(&mut self, pkt: AudioPacket) {
        if let Some(next) = self.next_seq {
            if pkt.seq < next {
                return; // too late
            }
        }
        self.queue.insert(pkt.seq, pkt);
        while self.queue.len() > self.max_frames {
            if let Some(&oldest) = self.queue.keys().next() {
                self.queue.remove(&oldest);
                self.next_seq = Some(oldest + 1);
            }
        }
    }

    /// Pop the next in-order audio packet once the buffer has reached its target depth.
    pub fn pop(&mut self) -> Option<AudioPacket> {
        if self.next_seq.is_none() {
            if self.queue.len() < self.target_frames {
                return None;
            }
            self.next_seq = self.queue.keys().next().copied();
        }
        let seq = self.next_seq?;
        self.next_seq = Some(seq + 1);
        self.queue.remove(&seq)
    }

    pub fn buffered_ms(&self) -> u32 {
        (self.queue.len() as u32) * FRAME_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_frame_roundtrip_and_mute() {
        let pcm: Vec<i16> = (0..SAMPLES_PER_FRAME)
            .map(|i| ((i as i32 * 37) % 10000) as i16)
            .collect();
        let pkt = encode_audio_frame(1, 10_000, &pcm).expect("encode");
        let decoded = decode_audio_frame(&pkt, &AudioConfig::default()).expect("decode");
        assert_eq!(decoded, pcm);

        let muted = decode_audio_frame(
            &pkt,
            &AudioConfig {
                muted: true,
                volume: 1.0,
            },
        )
        .expect("muted");
        assert!(muted.iter().all(|&s| s == 0));
    }

    #[test]
    fn jitter_buffer_reorders_and_waits_for_target_depth() {
        let mut jb = AudioJitterBuffer::new(20); // 2 frames
        let silence = vec![0i16; SAMPLES_PER_FRAME];
        let p2 = encode_audio_frame(2, 20_000, &silence).unwrap();
        let p1 = encode_audio_frame(1, 10_000, &silence).unwrap();

        jb.push(p2);
        assert!(jb.pop().is_none(), "must wait for 20ms target depth");
        jb.push(p1);
        assert_eq!(jb.pop().unwrap().seq, 1);
        assert_eq!(jb.pop().unwrap().seq, 2);
    }
}
