//! Hardware encoder/decoder autodetection with caching (Tasks 3.1, 3.3, 3.4).

use std::process::Command;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tracing::info;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodecKind {
    H264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncoderBackend {
    Nvenc,
    QuickSync,
    Amf,
    VideoToolbox,
    Vaapi,
    OpenH264Software,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedEncoder {
    pub backend: EncoderBackend,
    pub codec: CodecKind,
    pub name: String,
    pub hardware: bool,
    pub supports_yuv444: bool,
    pub supports_intra_refresh: bool,
}

static DETECTED_CACHE: OnceLock<Vec<DetectedEncoder>> = OnceLock::new();

/// Autodetect available hardware and software encoders (cached after first call).
pub fn detect_available_encoders() -> &'static [DetectedEncoder] {
    DETECTED_CACHE.get_or_init(probe_encoders_uncached)
}

fn probe_encoders_uncached() -> Vec<DetectedEncoder> {
    let mut list = Vec::new();

    // Probe real hardware encoders via ffmpeg when present (validates actual GPU driver support).
    let hw_candidates: &[(&str, EncoderBackend, CodecKind, bool)] = &[
        ("hevc_nvenc", EncoderBackend::Nvenc, CodecKind::Hevc, true),
        ("h264_nvenc", EncoderBackend::Nvenc, CodecKind::H264, false),
        ("av1_nvenc", EncoderBackend::Nvenc, CodecKind::Av1, false),
        (
            "hevc_qsv",
            EncoderBackend::QuickSync,
            CodecKind::Hevc,
            false,
        ),
        (
            "h264_qsv",
            EncoderBackend::QuickSync,
            CodecKind::H264,
            false,
        ),
        ("hevc_amf", EncoderBackend::Amf, CodecKind::Hevc, false),
        ("h264_amf", EncoderBackend::Amf, CodecKind::H264, false),
        (
            "hevc_videotoolbox",
            EncoderBackend::VideoToolbox,
            CodecKind::Hevc,
            false,
        ),
        (
            "h264_videotoolbox",
            EncoderBackend::VideoToolbox,
            CodecKind::H264,
            false,
        ),
        ("hevc_vaapi", EncoderBackend::Vaapi, CodecKind::Hevc, false),
        ("h264_vaapi", EncoderBackend::Vaapi, CodecKind::H264, false),
    ];

    if let Ok(output) = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for &(ff_name, backend, codec, yuv444) in hw_candidates {
                if stdout.contains(ff_name) && quick_probe_ffmpeg_encoder(ff_name) {
                    info!(
                        encoder = ff_name,
                        ?backend,
                        ?codec,
                        "Hardware encoder verified"
                    );
                    list.push(DetectedEncoder {
                        backend,
                        codec,
                        name: ff_name.to_string(),
                        hardware: true,
                        supports_yuv444: yuv444,
                        supports_intra_refresh: matches!(
                            backend,
                            EncoderBackend::Nvenc | EncoderBackend::QuickSync | EncoderBackend::Amf
                        ),
                    });
                }
            }
        }
    }

    // OpenH264 software encoder is always compiled in and available as universal fallback.
    list.push(DetectedEncoder {
        backend: EncoderBackend::OpenH264Software,
        codec: CodecKind::H264,
        name: "openh264".to_string(),
        hardware: false,
        supports_yuv444: false,
        supports_intra_refresh: false,
    });

    list
}

fn quick_probe_ffmpeg_encoder(ff_name: &str) -> bool {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc=duration=0.05:size=320x240:rate=30",
        "-frames:v",
        "1",
        "-c:v",
        ff_name,
    ]);
    if ff_name.ends_with("_nvenc") {
        cmd.args(["-preset", "p1", "-tune", "ull"]);
    }
    cmd.args(["-f", "null", "-"]);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}
