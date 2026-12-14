//! High-performance macOS screen capture backend:
//! Primary: in-memory CoreGraphics `CGDisplayCreateImage` (30-60 FPS, zero subprocess/disk I/O)
//! with live hardware cursor position overlay.
//! Fallback: native `/usr/sbin/screencapture -x -C -t bmp`.
#![cfg(target_os = "macos")]
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::{
    CaptureError, CaptureResult, CapturedFrame, FrameData, MonitorInfo, PixelFormat, ScreenCapturer,
};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

type CGDirectDisplayID = u32;
type CGImageRef = *const c_void;
type CGDataProviderRef = *const c_void;
type CFDataRef = *const c_void;
type CGEventRef = *mut c_void;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> CGDirectDisplayID;
    fn CGDisplayBounds(display: CGDirectDisplayID) -> CGRect;
    fn CGDisplayCreateImage(display: CGDirectDisplayID) -> CGImageRef;
    fn CGImageGetWidth(image: CGImageRef) -> usize;
    fn CGImageGetHeight(image: CGImageRef) -> usize;
    fn CGImageGetBytesPerRow(image: CGImageRef) -> usize;
    fn CGImageGetBitsPerPixel(image: CGImageRef) -> usize;
    fn CGImageGetDataProvider(image: CGImageRef) -> CGDataProviderRef;
    fn CGImageRelease(image: CGImageRef);
    fn CGDataProviderCopyData(provider: CGDataProviderRef) -> CFDataRef;
    fn CGEventCreate(source: *const c_void) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataGetBytePtr(data: CFDataRef) -> *const u8;
    fn CFDataGetLength(data: CFDataRef) -> isize;
    fn CFRelease(cf: *const c_void);
}

pub struct MacOsCapturer {
    started_at: Instant,
    frame_seq: u64,
    tmp_path: std::path::PathBuf,
}

impl MacOsCapturer {
    pub fn new() -> CaptureResult<Self> {
        let tmp_path =
            std::env::temp_dir().join(format!("taildesk_cap_{}.bmp", std::process::id()));
        Ok(Self {
            started_at: Instant::now(),
            frame_seq: 0,
            tmp_path,
        })
    }

    /// Draw a crisp arrow cursor directly onto the BGRA frame at the live macOS pointer location.
    fn overlay_cursor(bgra: &mut [u8], out_w: usize, out_h: usize) {
        let (nx, ny) = unsafe {
            let bounds = CGDisplayBounds(CGMainDisplayID());
            if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
                return;
            }
            let ev = CGEventCreate(std::ptr::null());
            if ev.is_null() {
                return;
            }
            let pt = CGEventGetLocation(ev);
            CFRelease(ev.cast());
            (
                ((pt.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0),
                ((pt.y - bounds.origin.y) / bounds.size.height).clamp(0.0, 1.0),
            )
        };

        let cx = (nx * out_w as f64) as isize;
        let cy = (ny * out_h as f64) as isize;

        // Crisp 15x15 Apple-style dark-fill, white-outline arrow cursor
        const ROWS: &[&str] = &[
            "W..............",
            "WW.............",
            "WBW............",
            "WBBW...........",
            "WBBBW..........",
            "WBBBBW.........",
            "WBBBBBW........",
            "WBBBBBBW.......",
            "WBBBBBBBW......",
            "WBBBBWWWW......",
            "WBBWBBW........",
            "WBW.WBBW.......",
            "WW..WBBW.......",
            ".....WW........",
        ];

        for (dy, row) in ROWS.iter().enumerate() {
            let py = cy + dy as isize;
            if py < 0 || py >= out_h as isize {
                continue;
            }
            for (dx, ch) in row.bytes().enumerate() {
                if ch == b'.' {
                    continue;
                }
                let px = cx + dx as isize;
                if px < 0 || px >= out_w as isize {
                    continue;
                }
                let idx = (py as usize * out_w + px as usize) * 4;
                if idx + 3 < bgra.len() {
                    if ch == b'W' {
                        bgra[idx] = 255;
                        bgra[idx + 1] = 255;
                        bgra[idx + 2] = 255;
                        bgra[idx + 3] = 255;
                    } else {
                        bgra[idx] = 16;
                        bgra[idx + 1] = 16;
                        bgra[idx + 2] = 20;
                        bgra[idx + 3] = 255;
                    }
                }
            }
        }
    }

    /// Fast in-memory capture via CoreGraphics `CGDisplayCreateImage` (no subprocess, no disk I/O).
    fn capture_coregraphics(&mut self) -> Option<CapturedFrame> {
        unsafe {
            let img = CGDisplayCreateImage(CGMainDisplayID());
            if img.is_null() {
                return None;
            }
            let width = CGImageGetWidth(img);
            let height = CGImageGetHeight(img);
            let bpr = CGImageGetBytesPerRow(img);
            let bpp = CGImageGetBitsPerPixel(img);
            if width < 16 || height < 16 || bpp != 32 {
                CGImageRelease(img);
                return None;
            }
            let provider = CGImageGetDataProvider(img);
            if provider.is_null() {
                CGImageRelease(img);
                return None;
            }
            let cf_data = CGDataProviderCopyData(provider);
            if cf_data.is_null() {
                CGImageRelease(img);
                return None;
            }
            let ptr = CFDataGetBytePtr(cf_data);
            let len = CFDataGetLength(cf_data) as usize;
            if ptr.is_null() || len < height * bpr {
                CFRelease(cf_data);
                CGImageRelease(img);
                return None;
            }
            let raw = std::slice::from_raw_parts(ptr, len);

            // Downscale Retina 2x if > 1920 wide for smooth 60 FPS encoding
            let step = if width > 1920 { 2usize } else { 1usize };
            let out_w = (width / step) & !1;
            let out_h = (height / step) & !1;
            let mut bgra = vec![255u8; out_w * out_h * 4];

            if step == 1 && bpr == out_w * 4 {
                bgra.copy_from_slice(&raw[..out_w * out_h * 4]);
            } else {
                for oy in 0..out_h {
                    let src_row = (oy * step) * bpr;
                    let dst_row = oy * out_w * 4;
                    for ox in 0..out_w {
                        let sp = src_row + (ox * step) * 4;
                        let dp = dst_row + ox * 4;
                        bgra[dp..dp + 4].copy_from_slice(&raw[sp..sp + 4]);
                    }
                }
            }

            CFRelease(cf_data);
            CGImageRelease(img);

            Self::overlay_cursor(&mut bgra, out_w, out_h);

            self.frame_seq += 1;
            Some(CapturedFrame {
                seq: self.frame_seq,
                width: out_w as u32,
                height: out_h as u32,
                format: PixelFormat::Bgra8,
                capture_ts_us: self.started_at.elapsed().as_micros() as u64,
                data: FrameData::Cpu {
                    pixels: bgra,
                    stride: (out_w * 4) as u32,
                },
            })
        }
    }

    fn capture_screencapture_fallback(&mut self) -> CaptureResult<Option<CapturedFrame>> {
        let status = Command::new("/usr/sbin/screencapture")
            .args([
                "-x",
                "-C",
                "-t",
                "bmp",
                self.tmp_path.to_str().unwrap_or("/tmp/td.bmp"),
            ])
            .status()
            .map_err(|e| CaptureError::Platform(format!("screencapture: {e}")))?;
        if !status.success() {
            return Err(CaptureError::Platform(
                "screencapture failed (grant Screen Recording permission in System Settings)"
                    .into(),
            ));
        }
        let raw = std::fs::read(&self.tmp_path)
            .map_err(|e| CaptureError::Platform(format!("read bmp: {e}")))?;
        if raw.len() < 54 || &raw[0..2] != b"BM" {
            return Err(CaptureError::Platform("invalid BMP output".into()));
        }
        let pixel_offset = u32::from_le_bytes([raw[10], raw[11], raw[12], raw[13]]) as usize;
        let width = i32::from_le_bytes([raw[18], raw[19], raw[20], raw[21]]).unsigned_abs();
        let height_signed = i32::from_le_bytes([raw[22], raw[23], raw[24], raw[25]]);
        let height = height_signed.unsigned_abs();
        let bpp = u16::from_le_bytes([raw[28], raw[29]]);
        if bpp != 24 && bpp != 32 {
            return Err(CaptureError::Platform(format!(
                "unsupported BMP bpp: {bpp}"
            )));
        }
        let bytes_per_px = (bpp / 8) as usize;
        let src_stride = (width as usize * bytes_per_px).div_ceil(4) * 4;
        let top_down = height_signed < 0;

        let step = if width > 1920 { 2usize } else { 1usize };
        let out_w = (width as usize / step) & !1;
        let out_h = (height as usize / step) & !1;
        let mut bgra = vec![255u8; out_w * out_h * 4];

        for oy in 0..out_h {
            let sy = oy * step;
            let bmp_row = if top_down {
                sy
            } else {
                (height as usize - 1).saturating_sub(sy)
            };
            let row_start = pixel_offset + bmp_row * src_stride;
            for ox in 0..out_w {
                let sx = ox * step;
                let sp = row_start + sx * bytes_per_px;
                if sp + 2 < raw.len() {
                    let dp = (oy * out_w + ox) * 4;
                    bgra[dp] = raw[sp];
                    bgra[dp + 1] = raw[sp + 1];
                    bgra[dp + 2] = raw[sp + 2];
                    bgra[dp + 3] = 255;
                }
            }
        }

        self.frame_seq += 1;
        Ok(Some(CapturedFrame {
            seq: self.frame_seq,
            width: out_w as u32,
            height: out_h as u32,
            format: PixelFormat::Bgra8,
            capture_ts_us: self.started_at.elapsed().as_micros() as u64,
            data: FrameData::Cpu {
                pixels: bgra,
                stride: (out_w * 4) as u32,
            },
        }))
    }
}

impl ScreenCapturer for MacOsCapturer {
    fn backend_name(&self) -> &'static str {
        "macos-coregraphics"
    }

    fn monitors(&self) -> CaptureResult<Vec<MonitorInfo>> {
        let bounds = unsafe { CGDisplayBounds(CGMainDisplayID()) };
        let w = (bounds.size.width as u32).max(1280);
        let h = (bounds.size.height as u32).max(720);
        Ok(vec![MonitorInfo {
            id: 0,
            name: "Main Display".into(),
            x: bounds.origin.x as i32,
            y: bounds.origin.y as i32,
            width: w,
            height: h,
            scale: 1.0,
            refresh_hz: 60,
            primary: true,
        }])
    }

    fn select(&mut self, _monitor_id: u32) -> CaptureResult<()> {
        Ok(())
    }

    fn next_frame(&mut self, _timeout: Duration) -> CaptureResult<Option<CapturedFrame>> {
        if let Some(frame) = self.capture_coregraphics() {
            return Ok(Some(frame));
        }
        self.capture_screencapture_fallback()
    }
}
