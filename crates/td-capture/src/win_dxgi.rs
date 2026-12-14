//! Windows DXGI Desktop Duplication capturer (Task 2.2) with automatic ACCESS_LOST recovery.
#![allow(unsafe_code)]

use std::time::{Duration, Instant};

use tracing::{debug, info, warn};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource,
    DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
};

use crate::{
    CaptureError, CaptureResult, CapturedFrame, FrameData, MonitorInfo, PixelFormat, ScreenCapturer,
};

pub struct DxgiCapturer {
    monitors: Vec<MonitorInfo>,
    selected_monitor: u32,
    device: Option<ID3D11Device>,
    context: Option<ID3D11DeviceContext>,
    duplication: Option<IDXGIOutputDuplication>,
    staging: Option<ID3D11Texture2D>,
    width: u32,
    height: u32,
    started_at: Instant,
    frame_seq: u64,
}

// SAFETY: DxgiCapturer is owned by a single capture thread at a time.
unsafe impl Send for DxgiCapturer {}

impl DxgiCapturer {
    pub fn new() -> CaptureResult<Self> {
        let monitors = enumerate_dxgi_monitors()?;
        if monitors.is_empty() {
            return Err(CaptureError::NoMonitors);
        }
        let primary_id = monitors
            .iter()
            .find(|m| m.primary)
            .map_or(monitors[0].id, |m| m.id);
        let mut cap = Self {
            monitors,
            selected_monitor: primary_id,
            device: None,
            context: None,
            duplication: None,
            staging: None,
            width: 0,
            height: 0,
            started_at: Instant::now(),
            frame_seq: 0,
        };
        cap.init_duplication(primary_id)?;
        Ok(cap)
    }

    pub fn d3d11_device(&self) -> Option<&ID3D11Device> {
        self.device.as_ref()
    }

    fn init_duplication(&mut self, monitor_id: u32) -> CaptureResult<()> {
        self.duplication = None;
        self.staging = None;
        self.device = None;
        self.context = None;

        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()
                .map_err(|e| CaptureError::Platform(format!("CreateDXGIFactory1: {e}")))?;

            let mut current_id = 0u32;
            let mut adapter_idx = 0u32;
            while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
                let mut output_idx = 0u32;
                while let Ok(output) = adapter.EnumOutputs(output_idx) {
                    if current_id == monitor_id {
                        let desc = output
                            .GetDesc()
                            .map_err(|e| CaptureError::Platform(format!("GetDesc: {e}")))?;
                        let w = (desc.DesktopCoordinates.right - desc.DesktopCoordinates.left)
                            .unsigned_abs();
                        let h = (desc.DesktopCoordinates.bottom - desc.DesktopCoordinates.top)
                            .unsigned_abs();

                        let mut device = None;
                        let mut context = None;
                        let feature_levels = [D3D_FEATURE_LEVEL_11_0];
                        D3D11CreateDevice(
                            &adapter,
                            D3D_DRIVER_TYPE_UNKNOWN,
                            None,
                            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                            Some(&feature_levels),
                            D3D11_SDK_VERSION,
                            Some(&mut device),
                            None,
                            Some(&mut context),
                        )
                        .map_err(|e| CaptureError::Platform(format!("D3D11CreateDevice: {e}")))?;

                        let device = device.ok_or_else(|| {
                            CaptureError::Platform("D3D11CreateDevice returned None".into())
                        })?;
                        let context = context.ok_or_else(|| {
                            CaptureError::Platform("D3D11CreateDevice context None".into())
                        })?;

                        let output1: IDXGIOutput1 = output.cast().map_err(|e| {
                            CaptureError::Platform(format!("cast IDXGIOutput1: {e}"))
                        })?;
                        let dupl = output1
                            .DuplicateOutput(&device)
                            .map_err(|e| CaptureError::Platform(format!("DuplicateOutput: {e}")))?;

                        let staging_desc = D3D11_TEXTURE2D_DESC {
                            Width: w,
                            Height: h,
                            MipLevels: 1,
                            ArraySize: 1,
                            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                                Count: 1,
                                Quality: 0,
                            },
                            Usage: D3D11_USAGE_STAGING,
                            BindFlags: 0,
                            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                            MiscFlags: 0,
                        };
                        let mut staging = None;
                        device
                            .CreateTexture2D(&staging_desc, None, Some(&mut staging))
                            .map_err(|e| {
                                CaptureError::Platform(format!("CreateTexture2D staging: {e}"))
                            })?;

                        info!(
                            monitor_id,
                            width = w,
                            height = h,
                            "DXGI Desktop Duplication initialized"
                        );
                        self.device = Some(device);
                        self.context = Some(context);
                        self.duplication = Some(dupl);
                        self.staging = staging;
                        self.width = w;
                        self.height = h;
                        self.selected_monitor = monitor_id;
                        return Ok(());
                    }
                    current_id += 1;
                    output_idx += 1;
                }
                adapter_idx += 1;
            }
        }
        Err(CaptureError::InvalidMonitor(monitor_id))
    }
}

fn enumerate_dxgi_monitors() -> CaptureResult<Vec<MonitorInfo>> {
    let mut monitors = Vec::new();
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()
            .map_err(|e| CaptureError::Platform(format!("CreateDXGIFactory1: {e}")))?;
        let mut id = 0u32;
        let mut adapter_idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
            let mut output_idx = 0u32;
            while let Ok(output) = adapter.EnumOutputs(output_idx) {
                if let Ok(desc) = output.GetDesc() {
                    if desc.AttachedToDesktop.as_bool() {
                        let r = desc.DesktopCoordinates;
                        let name = String::from_utf16_lossy(
                            &desc
                                .DeviceName
                                .iter()
                                .copied()
                                .take_while(|&c| c != 0)
                                .collect::<Vec<u16>>(),
                        );
                        monitors.push(MonitorInfo {
                            id,
                            name,
                            x: r.left,
                            y: r.top,
                            width: (r.right - r.left).unsigned_abs(),
                            height: (r.bottom - r.top).unsigned_abs(),
                            scale: 1.0,
                            refresh_hz: 60,
                            primary: r.left == 0 && r.top == 0,
                        });
                    }
                }
                id += 1;
                output_idx += 1;
            }
            adapter_idx += 1;
        }
    }
    Ok(monitors)
}

impl ScreenCapturer for DxgiCapturer {
    fn backend_name(&self) -> &'static str {
        "dxgi-desktop-duplication"
    }

    fn monitors(&self) -> CaptureResult<Vec<MonitorInfo>> {
        Ok(self.monitors.clone())
    }

    fn select(&mut self, monitor_id: u32) -> CaptureResult<()> {
        self.init_duplication(monitor_id)
    }

    fn next_frame(&mut self, timeout: Duration) -> CaptureResult<Option<CapturedFrame>> {
        let dupl = match &self.duplication {
            Some(d) => d.clone(),
            None => {
                self.init_duplication(self.selected_monitor)?;
                self.duplication
                    .clone()
                    .ok_or_else(|| CaptureError::Platform("duplication unavailable".into()))?
            }
        };

        let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;

        let acquire_res =
            unsafe { dupl.AcquireNextFrame(timeout_ms, &mut frame_info, &mut resource) };
        if let Err(err) = acquire_res {
            if err.code() == DXGI_ERROR_WAIT_TIMEOUT {
                return Ok(None);
            }
            if err.code() == DXGI_ERROR_ACCESS_LOST {
                warn!("DXGI_ERROR_ACCESS_LOST — recreating duplication session");
                self.init_duplication(self.selected_monitor)?;
                return Ok(None);
            }
            return Err(CaptureError::Platform(format!("AcquireNextFrame: {err}")));
        }

        let result = (|| -> CaptureResult<Option<CapturedFrame>> {
            let res = resource.ok_or_else(|| {
                CaptureError::Platform("AcquireNextFrame returned no resource".into())
            })?;
            let tex: ID3D11Texture2D = res
                .cast()
                .map_err(|e| CaptureError::Platform(format!("cast ID3D11Texture2D: {e}")))?;

            let context = self
                .context
                .as_ref()
                .ok_or_else(|| CaptureError::Platform("missing D3D11 context".into()))?;
            let staging = self
                .staging
                .as_ref()
                .ok_or_else(|| CaptureError::Platform("missing staging texture".into()))?;

            unsafe {
                context.CopyResource(staging, &tex);
                let mut mapped = Default::default();
                context
                    .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                    .map_err(|e| CaptureError::Platform(format!("Map staging: {e}")))?;

                let row_pitch = mapped.RowPitch as usize;
                let row_bytes = (self.width * 4) as usize;
                let mut pixels = vec![0u8; row_bytes * self.height as usize];
                let src_base = mapped.pData as *const u8;
                for y in 0..self.height as usize {
                    let src_row =
                        std::slice::from_raw_parts(src_base.add(y * row_pitch), row_bytes);
                    let dst_row = &mut pixels[y * row_bytes..(y + 1) * row_bytes];
                    dst_row.copy_from_slice(src_row);
                }
                context.Unmap(staging, 0);

                self.frame_seq += 1;
                debug!(
                    seq = self.frame_seq,
                    w = self.width,
                    h = self.height,
                    "DXGI frame captured"
                );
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
        })();

        unsafe {
            let _ = dupl.ReleaseFrame();
        }
        result
    }
}
