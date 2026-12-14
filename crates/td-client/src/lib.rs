//! Viewer-side video receiver, frame reassembler, decoder, and end-to-end metrics (Task 3.8 & 3.9).

use std::time::{Duration, Instant};

use anyhow::Result;
use td_codec::{VideoDecoder, YuvNv12};
use td_render::StageMetrics;
use td_transport::FrameReassembler;

#[derive(Debug, Clone)]
pub struct ViewerSessionReport {
    pub frames_decoded: u64,
    pub last_width: u32,
    pub last_height: u32,
    pub metrics: StageMetrics,
}

/// Receive video datagrams from a QUIC connection, reassemble frames, decode via `decoder`,
/// and invoke `on_frame` for each decoded NV12 frame until `max_frames` or timeout.
pub async fn run_viewer_video_loop<F>(
    conn: quinn::Connection,
    decoder: &mut dyn VideoDecoder,
    max_frames: Option<u64>,
    idle_timeout: Duration,
    mut on_frame: F,
) -> Result<ViewerSessionReport>
where
    F: FnMut(&YuvNv12, &StageMetrics),
{
    let mut reassembler = FrameReassembler::new(8);
    let mut metrics = StageMetrics {
        codec: "H.264".into(),
        encoder: decoder.backend_name().into(),
        ..Default::default()
    };

    let mut frames_decoded = 0u64;
    let mut last_width = 0u32;
    let mut last_height = 0u32;
    let mut total_bytes = 0u64;
    let started = Instant::now();

    loop {
        if let Some(limit) = max_frames {
            if frames_decoded >= limit {
                break;
            }
        }
        let dgram = match tokio::time::timeout(idle_timeout, conn.read_datagram()).await {
            Ok(Ok(d)) => d,
            Ok(Err(_)) | Err(_) => break,
        };
        total_bytes += dgram.len() as u64;

        if let Some(frame) = reassembler.push(&dgram)? {
            let t_dec = Instant::now();
            if let Some(nv12) = decoder.decode(&frame.payload)? {
                let dec_ms = t_dec.elapsed().as_secs_f32() * 1000.0;
                frames_decoded += 1;
                last_width = nv12.width;
                last_height = nv12.height;

                let elapsed = started.elapsed().as_secs_f32().max(0.001);
                metrics.fps = frames_decoded as f32 / elapsed;
                metrics.width = nv12.width;
                metrics.height = nv12.height;
                metrics.decode_ms = dec_ms;
                metrics.network_ms = (conn.rtt().as_secs_f32() * 1000.0) * 0.5;
                metrics.bitrate_mbps = (total_bytes as f32 * 8.0) / (elapsed * 1_000_000.0);
                metrics.push_rtt(conn.rtt().as_secs_f32() * 1000.0);

                on_frame(&nv12, &metrics);
            }
        }
    }

    Ok(ViewerSessionReport {
        frames_decoded,
        last_width,
        last_height,
        metrics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use td_codec::{OpenH264Decoder, OpenH264Encoder};
    use td_crypto::DeviceIdentity;
    use td_host::run_host_video_loop;
    use td_testkit::SyntheticCapturer;
    use td_transport::{FingerprintPolicy, QuicClient, QuicServer};

    #[tokio::test]
    async fn end_to_end_loopback_video_session_streams_and_decodes_frames() {
        let host_id = DeviceIdentity::generate();
        let server = QuicServer::bind(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            &host_id,
        )
        .expect("bind");
        let addr = server.local_addr().expect("addr");

        let host_task = tokio::spawn(async move {
            let conn = server.accept().await.unwrap().await.unwrap();
            let mut cap = SyntheticCapturer::new(320, 180, 60);
            let mut enc = OpenH264Encoder::new(320, 180, 3_000, 60).expect("enc");
            let stats = run_host_video_loop(conn.clone(), &mut cap, &mut enc, 60, Some(8))
                .await
                .expect("host loop");
            // Keep connection alive briefly so client receives final datagrams
            tokio::time::sleep(Duration::from_millis(50)).await;
            stats
        });

        let client =
            QuicClient::new(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).expect("client");
        let conn = client
            .connect(addr, FingerprintPolicy::AcceptAny)
            .await
            .expect("connect");

        let mut dec = OpenH264Decoder::new().expect("dec");
        let report = run_viewer_video_loop(
            conn,
            &mut dec,
            Some(6),
            Duration::from_secs(3),
            |_nv12, _metrics| {},
        )
        .await
        .expect("viewer loop");

        let host_stats = host_task.await.expect("host join");
        assert_eq!(host_stats.frames_sent, 8);
        assert!(report.frames_decoded >= 6);
        assert_eq!(report.last_width, 320);
        assert_eq!(report.last_height, 180);
    }
}
