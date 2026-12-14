//! OpenH264 low-latency software encoder and decoder (Tasks 3.2, 3.6).

use openh264::decoder::Decoder;
use openh264::encoder::{BitRate, Encoder, EncoderConfig, FrameRate, RateControlMode, UsageType};
use openh264::formats::YUVSource;
use openh264::OpenH264API;
use td_capture::{CapturedFrame, FrameData};

use crate::color::{bgra_to_i420, i420_to_nv12, YuvI420, YuvNv12};
use crate::{
    CodecError, CodecKind, CodecResult, EncodedChunk, EncoderBackend, EncoderCaps, VideoDecoder,
    VideoEncoder,
};

pub struct OpenH264Encoder {
    encoder: Encoder,
    bitrate_kbps: u32,
    fps: u32,
    width: u32,
    height: u32,
}

impl OpenH264Encoder {
    pub fn new(width: u32, height: u32, bitrate_kbps: u32, fps: u32) -> CodecResult<Self> {
        let cfg = EncoderConfig::new()
            .bitrate(BitRate::from_bps(bitrate_kbps * 1000))
            .max_frame_rate(FrameRate::from_hz(fps as f32))
            .rate_control_mode(RateControlMode::Bitrate)
            .usage_type(UsageType::ScreenContentRealTime)
            .skip_frames(false);

        let api = OpenH264API::from_source();
        let encoder = Encoder::with_api_config(api, cfg)
            .map_err(|e| CodecError::Encode(format!("OpenH264 init: {e}")))?;

        Ok(Self {
            encoder,
            bitrate_kbps,
            fps,
            width,
            height,
        })
    }
}

impl VideoEncoder for OpenH264Encoder {
    fn caps(&self) -> EncoderCaps {
        EncoderCaps {
            backend: EncoderBackend::OpenH264Software,
            codec: CodecKind::H264,
            hardware: false,
            supports_yuv444: false,
            supports_intra_refresh: false,
        }
    }

    fn encode(&mut self, frame: &CapturedFrame, force_idr: bool) -> CodecResult<Vec<EncodedChunk>> {
        if force_idr {
            self.encoder.force_intra_frame();
        }
        let FrameData::Cpu { pixels, stride } = &frame.data;
        let i420 = bgra_to_i420(pixels, frame.width, frame.height, *stride);
        let yuv = YuvI420Ref(&i420);

        let bitstream = self
            .encoder
            .encode(&yuv)
            .map_err(|e| CodecError::Encode(format!("OpenH264 encode: {e}")))?;

        let bytes = bitstream.to_vec();
        let is_keyframe = matches!(
            bitstream.frame_type(),
            openh264::encoder::FrameType::IDR | openh264::encoder::FrameType::I
        );

        Ok(vec![EncodedChunk {
            seq: frame.seq,
            capture_ts_us: frame.capture_ts_us,
            is_keyframe,
            data: bytes,
        }])
    }

    fn set_bitrate(&mut self, kbps: u32) -> CodecResult<()> {
        self.bitrate_kbps = kbps.max(250);
        // Recreate with updated bitrate cleanly for OpenH264
        *self = Self::new(self.width, self.height, self.bitrate_kbps, self.fps)?;
        Ok(())
    }

    fn set_fps(&mut self, fps: u32) -> CodecResult<()> {
        self.fps = fps.clamp(1, 240);
        *self = Self::new(self.width, self.height, self.bitrate_kbps, self.fps)?;
        Ok(())
    }
}

struct YuvI420Ref<'a>(&'a YuvI420);

impl YUVSource for YuvI420Ref<'_> {
    fn dimensions(&self) -> (usize, usize) {
        (self.0.width as usize, self.0.height as usize)
    }

    fn strides(&self) -> (usize, usize, usize) {
        let w = self.0.width as usize;
        let uv_w = w.div_ceil(2);
        (w, uv_w, uv_w)
    }

    fn y(&self) -> &[u8] {
        &self.0.y
    }

    fn u(&self) -> &[u8] {
        &self.0.u
    }

    fn v(&self) -> &[u8] {
        &self.0.v
    }
}

pub struct OpenH264Decoder {
    decoder: Decoder,
}

impl OpenH264Decoder {
    pub fn new() -> CodecResult<Self> {
        let decoder = Decoder::new()
            .map_err(|e| CodecError::Decode(format!("OpenH264 decoder init: {e}")))?;
        Ok(Self { decoder })
    }
}

impl VideoDecoder for OpenH264Decoder {
    fn backend_name(&self) -> &'static str {
        "openh264-sw"
    }

    fn decode(&mut self, nal_bytes: &[u8]) -> CodecResult<Option<YuvNv12>> {
        let maybe_yuv = self
            .decoder
            .decode(nal_bytes)
            .map_err(|e| CodecError::Decode(format!("OpenH264 decode: {e}")))?;

        let Some(yuv) = maybe_yuv else {
            return Ok(None);
        };

        let (w, h) = yuv.dimensions();
        let (sy, su, sv) = yuv.strides();
        let uv_w = w.div_ceil(2);
        let uv_h = h.div_ceil(2);

        let mut y_out = Vec::with_capacity(w * h);
        for row in 0..h {
            y_out.extend_from_slice(&yuv.y()[row * sy..row * sy + w]);
        }
        let mut u_out = Vec::with_capacity(uv_w * uv_h);
        for row in 0..uv_h {
            u_out.extend_from_slice(&yuv.u()[row * su..row * su + uv_w]);
        }
        let mut v_out = Vec::with_capacity(uv_w * uv_h);
        for row in 0..uv_h {
            v_out.extend_from_slice(&yuv.v()[row * sv..row * sv + uv_w]);
        }

        let i420 = YuvI420 {
            width: w as u32,
            height: h as u32,
            y: y_out,
            u: u_out,
            v: v_out,
        };
        Ok(Some(i420_to_nv12(&i420)))
    }
}
