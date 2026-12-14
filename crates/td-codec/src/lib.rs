//! Video encoding, decoding, hardware autodetection, and color conversion for TailDesk.

pub mod color;
pub mod detect;
pub mod sw_openh264;

use td_capture::CapturedFrame;
use thiserror::Error;

pub use color::{
    bgra_to_i420, bgra_to_nv12, i420_to_nv12, nv12_to_rgba, psnr_db, YuvI420, YuvNv12,
};
pub use detect::{detect_available_encoders, CodecKind, DetectedEncoder, EncoderBackend};
pub use sw_openh264::{OpenH264Decoder, OpenH264Encoder};

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("Encoder error: {0}")]
    Encode(String),

    #[error("Decoder error: {0}")]
    Decode(String),

    #[error("Unsupported codec or backend: {0}")]
    Unsupported(String),
}

pub type CodecResult<T> = Result<T, CodecError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderCaps {
    pub backend: EncoderBackend,
    pub codec: CodecKind,
    pub hardware: bool,
    pub supports_yuv444: bool,
    pub supports_intra_refresh: bool,
}

#[derive(Debug, Clone)]
pub struct EncodedChunk {
    pub seq: u64,
    pub capture_ts_us: u64,
    pub is_keyframe: bool,
    pub data: Vec<u8>,
}

pub trait VideoEncoder: Send {
    fn caps(&self) -> EncoderCaps;
    fn encode(&mut self, frame: &CapturedFrame, force_idr: bool) -> CodecResult<Vec<EncodedChunk>>;
    fn set_bitrate(&mut self, kbps: u32) -> CodecResult<()>;
    fn set_fps(&mut self, fps: u32) -> CodecResult<()>;
}

pub trait VideoDecoder: Send {
    fn backend_name(&self) -> &'static str;
    fn decode(&mut self, nal_bytes: &[u8]) -> CodecResult<Option<YuvNv12>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use td_capture::ScreenCapturer;
    use td_testkit::SyntheticCapturer;

    #[test]
    fn color_bgra_to_nv12_and_back_preserves_primary_colors() {
        // 4x4 pure green BGRA (B=0, G=255, R=0, A=255)
        let mut bgra = vec![0u8; 4 * 4 * 4];
        for px in bgra.as_chunks_mut::<4>().0 {
            px[0] = 0;
            px[1] = 255;
            px[2] = 0;
            px[3] = 255;
        }
        let nv12 = bgra_to_nv12(&bgra, 4, 4, 16);
        let rgba = nv12_to_rgba(&nv12);
        // Check first pixel is close to pure green (R~0, G~255, B~0)
        assert!(rgba[0] < 10, "R={}", rgba[0]);
        assert!(rgba[1] > 245, "G={}", rgba[1]);
        assert!(rgba[2] < 10, "B={}", rgba[2]);
    }

    #[test]
    fn openh264_encode_decode_synthetic_psnr_above_35db() {
        let mut cap = SyntheticCapturer::new(320, 180, 60);
        let frame = cap
            .next_frame(Duration::from_millis(16))
            .unwrap()
            .expect("synthetic frame");

        let mut enc = OpenH264Encoder::new(320, 180, 4_000, 60).expect("enc");
        let mut dec = OpenH264Decoder::new().expect("dec");

        let chunks = enc.encode(&frame, true).expect("encode");
        assert!(!chunks.is_empty());
        assert!(chunks[0].is_keyframe);
        assert!(!chunks[0].data.is_empty());

        let decoded = dec
            .decode(&chunks[0].data)
            .expect("decode")
            .expect("decoded nv12");
        assert_eq!(decoded.width, 320);
        assert_eq!(decoded.height, 180);

        let td_capture::FrameData::Cpu { pixels, stride } = &frame.data;
        let orig_nv12 = bgra_to_nv12(pixels, 320, 180, *stride);
        let psnr = psnr_db(&orig_nv12.y, &decoded.y);
        assert!(psnr > 35.0, "expected PSNR > 35 dB, got {psnr:.2} dB");
    }

    #[test]
    fn detect_encoders_always_includes_openh264() {
        let encs = detect_available_encoders();
        assert!(encs.iter().any(|e| e.name == "openh264"));
    }
}
