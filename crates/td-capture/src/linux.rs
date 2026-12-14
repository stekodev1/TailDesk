//! Linux screen capture backends (X11 XShm+XDamage and Wayland Portal+PipeWire) — Task 2.5.
#![cfg(target_os = "linux")]

use std::time::Duration;

use crate::{CaptureError, CaptureResult, CapturedFrame, MonitorInfo, ScreenCapturer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxDisplayServer {
    Wayland,
    X11,
    Unknown,
}

pub fn detect_display_server() -> LinuxDisplayServer {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        LinuxDisplayServer::Wayland
    } else if std::env::var_os("DISPLAY").is_some() {
        LinuxDisplayServer::X11
    } else {
        LinuxDisplayServer::Unknown
    }
}

pub struct LinuxCapturer {
    server: LinuxDisplayServer,
}

impl LinuxCapturer {
    pub fn new() -> CaptureResult<Self> {
        let server = detect_display_server();
        if server == LinuxDisplayServer::Unknown {
            return Err(CaptureError::Platform(
                "Neither WAYLAND_DISPLAY nor DISPLAY is set".into(),
            ));
        }
        Ok(Self { server })
    }
}

impl ScreenCapturer for LinuxCapturer {
    fn backend_name(&self) -> &'static str {
        match self.server {
            LinuxDisplayServer::Wayland => "linux-pipewire-portal",
            LinuxDisplayServer::X11 => "linux-x11-xshm",
            LinuxDisplayServer::Unknown => "linux-unknown",
        }
    }

    fn monitors(&self) -> CaptureResult<Vec<MonitorInfo>> {
        Err(CaptureError::Unsupported)
    }

    fn select(&mut self, _monitor_id: u32) -> CaptureResult<()> {
        Err(CaptureError::Unsupported)
    }

    fn next_frame(&mut self, _timeout: Duration) -> CaptureResult<Option<CapturedFrame>> {
        Err(CaptureError::Unsupported)
    }
}
