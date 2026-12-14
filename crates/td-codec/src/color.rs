//! Color space conversions (BT.709 BGRA <-> I420 / NV12) and PSNR quality metric (Task 3.5).

/// Planar YUV 4:2:0 (I420) buffer.
#[derive(Debug, Clone)]
pub struct YuvI420 {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

/// Semi-planar NV12 buffer (Y plane + interleaved UV plane), ready for GPU upload / wgpu shader.
#[derive(Debug, Clone)]
pub struct YuvNv12 {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub uv: Vec<u8>,
}

/// Convert BGRA8 to I420 (BT.709 full-range approximation for crisp desktop text).
pub fn bgra_to_i420(bgra: &[u8], width: u32, height: u32, stride: u32) -> YuvI420 {
    let w = width as usize;
    let h = height as usize;
    let stride = stride as usize;
    let uv_w = w.div_ceil(2);
    let uv_h = h.div_ceil(2);

    let mut y_plane = vec![0u8; w * h];
    let mut u_plane = vec![128u8; uv_w * uv_h];
    let mut v_plane = vec![128u8; uv_w * uv_h];

    for row in 0..h {
        let row_off = row * stride;
        for col in 0..w {
            let px = row_off + col * 4;
            let b = bgra[px] as i32;
            let g = bgra[px + 1] as i32;
            let r = bgra[px + 2] as i32;

            // BT.709 coefficients (scaled by 256)
            let y = ((54 * r + 183 * g + 18 * b + 128) >> 8).clamp(0, 255) as u8;
            y_plane[row * w + col] = y;

            if (row & 1) == 0 && (col & 1) == 0 {
                let u = (((-29 * r - 99 * g + 128 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
                let v = (((128 * r - 116 * g - 12 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
                u_plane[(row / 2) * uv_w + (col / 2)] = u;
                v_plane[(row / 2) * uv_w + (col / 2)] = v;
            }
        }
    }

    YuvI420 {
        width,
        height,
        y: y_plane,
        u: u_plane,
        v: v_plane,
    }
}

/// Convert BGRA8 directly to NV12 (Y plane + interleaved UV plane).
pub fn bgra_to_nv12(bgra: &[u8], width: u32, height: u32, stride: u32) -> YuvNv12 {
    let i420 = bgra_to_i420(bgra, width, height, stride);
    i420_to_nv12(&i420)
}

/// Convert I420 planar to NV12 semi-planar.
pub fn i420_to_nv12(src: &YuvI420) -> YuvNv12 {
    let mut uv = Vec::with_capacity(src.u.len() * 2);
    for (&u, &v) in src.u.iter().zip(src.v.iter()) {
        uv.push(u);
        uv.push(v);
    }
    YuvNv12 {
        width: src.width,
        height: src.height,
        y: src.y.clone(),
        uv,
    }
}

/// Convert NV12 semi-planar back to RGBA8 (BT.709).
pub fn nv12_to_rgba(src: &YuvNv12) -> Vec<u8> {
    let w = src.width as usize;
    let h = src.height as usize;
    let uv_w = w.div_ceil(2);
    let mut rgba = vec![255u8; w * h * 4];

    for row in 0..h {
        for col in 0..w {
            let y = src.y[row * w + col] as f32;
            let uv_idx = ((row / 2) * uv_w + (col / 2)) * 2;
            let u = src.uv[uv_idx] as f32 - 128.0;
            let v = src.uv[uv_idx + 1] as f32 - 128.0;

            let r = (y + 1.5748 * v).round().clamp(0.0, 255.0) as u8;
            let g = (y - 0.1873 * u - 0.4681 * v).round().clamp(0.0, 255.0) as u8;
            let b = (y + 1.8556 * u).round().clamp(0.0, 255.0) as u8;

            let out = (row * w + col) * 4;
            rgba[out] = r;
            rgba[out + 1] = g;
            rgba[out + 2] = b;
            rgba[out + 3] = 255;
        }
    }
    rgba
}

/// Compute Peak Signal-to-Noise Ratio (dB) between two equal-sized RGB/RGBA/Y plane buffers.
pub fn psnr_db(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    if a.is_empty() {
        return f64::INFINITY;
    }
    let mse: f64 = a
        .iter()
        .zip(b.iter())
        .map(|(&x, &y)| {
            let d = x as f64 - y as f64;
            d * d
        })
        .sum::<f64>()
        / a.len() as f64;
    if mse <= 1e-12 {
        return 99.0;
    }
    10.0 * ((255.0_f64 * 255.0_f64) / mse).log10()
}
