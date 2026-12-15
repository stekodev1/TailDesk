//! Native Windows WASAPI Loopback system audio capture (zero external crates).
#![cfg(windows)]
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

pub struct CapturedAudioChunk {
    pub sample_rate: u32,
    pub channels: u16,
    pub pcm_i16_le: Vec<u8>,
}

/// Capture system playback audio via Windows WASAPI Loopback until `stop` becomes true.
pub fn run_wasapi_loopback<F>(stop: Arc<AtomicBool>, mut on_chunk: F) -> Result<(), String>
where
    F: FnMut(CapturedAudioChunk),
{
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = run_inner(&stop, &mut on_chunk);
        CoUninitialize();
        res
    }
}

unsafe fn run_inner<F>(stop: &Arc<AtomicBool>, on_chunk: &mut F) -> Result<(), String>
where
    F: FnMut(CapturedAudioChunk),
{
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|e| format!("GetDefaultAudioEndpoint: {e}"))?;
    let audio_client: IAudioClient = device
        .Activate(CLSCTX_ALL, None)
        .map_err(|e| format!("IAudioClient activate: {e}"))?;

    let mix_fmt_ptr: *mut WAVEFORMATEX = audio_client
        .GetMixFormat()
        .map_err(|e| format!("GetMixFormat: {e}"))?;
    if mix_fmt_ptr.is_null() {
        return Err("WASAPI GetMixFormat returned null".into());
    }

    let fmt = *mix_fmt_ptr;
    let sample_rate = fmt.nSamplesPerSec;
    let channels = fmt.nChannels.max(1);
    let bits_per_sample = fmt.wBitsPerSample;
    let is_float = fmt.wFormatTag == WAVE_FORMAT_IEEE_FLOAT
        || (fmt.wFormatTag == WAVE_FORMAT_EXTENSIBLE && {
            let ext = &*(mix_fmt_ptr as *const WAVEFORMATEXTENSIBLE);
            // KSDATAFORMAT_SUBTYPE_IEEE_FLOAT starts with 0x00000003
            ext.SubFormat.data1 == 3
        });

    // 40 ms buffer duration (in 100-ns units)
    let hns_duration = 400_000i64;
    let init_res = audio_client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK,
        hns_duration,
        0,
        mix_fmt_ptr,
        None,
    );
    CoTaskMemFree(Some(mix_fmt_ptr as *const _));
    init_res.map_err(|e| format!("IAudioClient::Initialize loopback: {e}"))?;

    let capture_client: IAudioCaptureClient = audio_client
        .GetService()
        .map_err(|e| format!("GetService IAudioCaptureClient: {e}"))?;
    audio_client
        .Start()
        .map_err(|e| format!("IAudioClient::Start: {e}"))?;

    let mut accum: Vec<u8> = Vec::with_capacity(8192);
    // ~20 ms stereo i16 chunk target
    let target_bytes = ((sample_rate as usize / 50) * 2 * 2).max(1920);

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(8));
        loop {
            let packet_frames = match capture_client.GetNextPacketSize() {
                Ok(n) => n,
                Err(_) => break,
            };
            if packet_frames == 0 {
                break;
            }
            let mut data_ptr = std::ptr::null_mut();
            let mut num_frames = 0u32;
            let mut flags = 0u32;
            if capture_client
                .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                .is_err()
            {
                break;
            }

            let silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0 || data_ptr.is_null();
            if !silent && num_frames > 0 {
                let total_frames = num_frames as usize;
                let ch = channels as usize;
                if is_float && bits_per_sample == 32 {
                    let floats =
                        std::slice::from_raw_parts(data_ptr as *const f32, total_frames * ch);
                    for f in 0..total_frames {
                        let l = floats[f * ch].clamp(-1.0, 1.0);
                        let r = if ch >= 2 {
                            floats[f * ch + 1].clamp(-1.0, 1.0)
                        } else {
                            l
                        };
                        accum.extend_from_slice(&((l * 32767.0) as i16).to_le_bytes());
                        accum.extend_from_slice(&((r * 32767.0) as i16).to_le_bytes());
                    }
                } else if bits_per_sample == 16 {
                    let ints =
                        std::slice::from_raw_parts(data_ptr as *const i16, total_frames * ch);
                    for f in 0..total_frames {
                        let l = ints[f * ch];
                        let r = if ch >= 2 { ints[f * ch + 1] } else { l };
                        accum.extend_from_slice(&l.to_le_bytes());
                        accum.extend_from_slice(&r.to_le_bytes());
                    }
                }
            }

            let _ = capture_client.ReleaseBuffer(num_frames);

            if accum.len() >= target_bytes {
                let chunk = std::mem::take(&mut accum);
                // Only send non-silent chunks to save bandwidth
                let has_signal = chunk
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .any(|&b| i16::from_le_bytes(b).abs() > 24);
                if has_signal {
                    on_chunk(CapturedAudioChunk {
                        sample_rate,
                        channels: 2,
                        pcm_i16_le: chunk,
                    });
                }
            }
        }
    }

    let _ = audio_client.Stop();
    Ok(())
}
