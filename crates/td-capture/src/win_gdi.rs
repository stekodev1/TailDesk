//! Windows GDI BitBlt fallback capturer (Task 2.3).
#![allow(unsafe_code)]

use std::time::{Duration, Instant};

use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

use crate::{
    CaptureError, CaptureResult, CapturedFrame, FrameData, MonitorInfo, PixelFormat, ScreenCapturer,
};

pub struct GdiCapturer {
    width: u32,
    height: u32,
    started_at: Instant,
    frame_seq: u64,
}

impl GdiCapturer {
    pub fn new() -> CaptureResult<Self> {
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        if w <= 0 || h <= 0 {
            return Err(CaptureError::NoMonitors);
        }
        Ok(Self {
            width: w as u32,
            height: h as u32,
            started_at: Instant::now(),
            frame_seq: 0,
        })
    }
}

impl ScreenCapturer for GdiCapturer {
    fn backend_name(&self) -> &'static str {
        "win-gdi-bitblt"
    }

    fn monitors(&self) -> CaptureResult<Vec<MonitorInfo>> {
        Ok(vec![MonitorInfo {
            id: 0,
            name: "PRIMARY".into(),
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
            scale: 1.0,
            refresh_hz: 60,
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
        unsafe {
            let hdc_screen = GetDC(None);
            if hdc_screen.is_invalid() {
                return Err(CaptureError::Platform("GetDC failed".into()));
            }
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            let hbm = CreateCompatibleBitmap(hdc_screen, self.width as i32, self.height as i32);
            let old = SelectObject(hdc_mem, hbm);

            let blit_ok = BitBlt(
                hdc_mem,
                0,
                0,
                self.width as i32,
                self.height as i32,
                hdc_screen,
                0,
                0,
                SRCCOPY,
            );

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.width as i32,
                    biHeight: -(self.height as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            if let Err(e) = blit_ok {
                SelectObject(hdc_mem, old);
                let _ = DeleteObject(hbm);
                let _ = DeleteDC(hdc_mem);
                ReleaseDC(None, hdc_screen);
                return Err(CaptureError::Platform(format!("GDI BitBlt failed: {e}")));
            }
            SelectObject(hdc_mem, old);

            let mut pixels = vec![0u8; (self.width * self.height * 4) as usize];
            let lines = GetDIBits(
                hdc_mem,
                hbm,
                0,
                self.height,
                Some(pixels.as_mut_ptr().cast()),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            let _ = DeleteObject(hbm);
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(None, hdc_screen);

            if lines == 0 {
                return Err(CaptureError::Platform(
                    "GDI GetDIBits returned 0 lines".into(),
                ));
            }

            self.frame_seq += 1;
            Ok(Some(CapturedFrame {
                seq: self.frame_seq,
                width: self.width,
                height: self.height,
                format: PixelFormat::Bgra8,
                capture_ts_us: self.started_at.elapsed().as_micros() as u64,
                data: FrameData::Cpu {
                    pixels,
                    stride: self.width * 4,
                },
            }))
        }
    }
}
