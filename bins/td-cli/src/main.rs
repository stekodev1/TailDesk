//! TailDesk diagnostic, streaming, and benchmark CLI (`td-cli`).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use bytes::Bytes;
use clap::{Parser, Subcommand};
use td_client::run_viewer_video_loop;
use td_codec::{detect_available_encoders, OpenH264Decoder, OpenH264Encoder};
use td_common::brand::{ALPN_PROBE, DEFAULT_PORT};
use td_crypto::DeviceIdentity;
use td_host::run_host_video_loop;
use td_testkit::SyntheticCapturer;
use td_transport::{FingerprintPolicy, QuicClient, QuicServer};

#[derive(Parser)]
#[command(
    name = "td-cli",
    version,
    about = "TailDesk diagnostic & benchmark CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List detected hardware and software video encoders.
    Codecs,
    /// Measure QUIC datagram RTT against a target host (or built-in loopback server).
    Ping {
        #[arg(long)]
        addr: Option<SocketAddr>,
        #[arg(long, default_value_t = false)]
        loopback: bool,
        #[arg(short, long, default_value_t = 10)]
        count: u32,
    },
    /// Measure QUIC datagram throughput and RTT (or built-in loopback benchmark).
    BenchNet {
        #[arg(long)]
        addr: Option<SocketAddr>,
        #[arg(long, default_value_t = false)]
        loopback: bool,
        #[arg(short, long, default_value_t = 2)]
        seconds: u64,
    },
    /// End-to-end loopback video latency benchmark (capture -> encode -> QUIC -> decode -> render).
    Latency {
        #[arg(long, default_value_t = 640)]
        width: u32,
        #[arg(long, default_value_t = 360)]
        height: u32,
        #[arg(long, default_value_t = 30)]
        frames: u64,
    },
    /// Start a standalone video host (synthetic or real screen).
    Host {
        #[arg(long, default_value_t = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), DEFAULT_PORT))]
        bind: SocketAddr,
        #[arg(long, default_value_t = true)]
        synthetic: bool,
        #[arg(long, default_value_t = 60)]
        fps: u32,
    },
    /// Connect to a video host and decode incoming frames with metrics.
    View {
        #[arg(long)]
        addr: SocketAddr,
        #[arg(long, default_value_t = 60)]
        frames: u64,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Codecs => {
            let encoders = detect_available_encoders();
            println!("Detected video encoders ({}):", encoders.len());
            for e in encoders {
                println!(
                    "  - {:<18} codec={:?} hw={} yuv444={} intra_refresh={}",
                    e.name, e.codec, e.hardware, e.supports_yuv444, e.supports_intra_refresh
                );
            }
            Ok(())
        }
        Commands::Ping {
            addr,
            loopback,
            count,
        } => run_ping(addr, loopback, count).await,
        Commands::BenchNet {
            addr,
            loopback,
            seconds,
        } => run_bench_net(addr, loopback, seconds).await,
        Commands::Latency {
            width,
            height,
            frames,
        } => run_latency_bench(width, height, frames).await,
        Commands::Host {
            bind,
            synthetic,
            fps,
        } => run_host(bind, synthetic, fps).await,
        Commands::View { addr, frames } => run_view(addr, frames).await,
    }
}

async fn run_latency_bench(width: u32, height: u32, frames: u64) -> Result<()> {
    let id = DeviceIdentity::generate();
    let server = QuicServer::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), &id)?;
    let addr = server.local_addr()?;

    let host_task = tokio::spawn(async move {
        let conn = server.accept().await.unwrap().await.unwrap();
        let mut cap = SyntheticCapturer::new(width, height, 60);
        let mut enc = OpenH264Encoder::new(width, height, 6_000, 60)?;
        let stats = run_host_video_loop(conn.clone(), &mut cap, &mut enc, 60, Some(frames)).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        Ok::<_, anyhow::Error>(stats)
    });

    let client = QuicClient::new(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))?;
    let conn = client.connect(addr, FingerprintPolicy::AcceptAny).await?;
    let mut dec = OpenH264Decoder::new()?;
    let mut render_ms_sum = 0.0_f64;
    let mut render_count = 0u64;

    let report = run_viewer_video_loop(
        conn,
        &mut dec,
        Some(frames),
        Duration::from_secs(5),
        |nv12, _metrics| {
            let t = Instant::now();
            let _rgba = td_render::render_nv12_offscreen(nv12);
            render_ms_sum += t.elapsed().as_secs_f64() * 1000.0;
            render_count += 1;
        },
    )
    .await?;

    let host_stats = host_task.await??;
    let avg_render_ms = render_ms_sum / render_count.max(1) as f64;
    let total_ms = host_stats.avg_capture_ms
        + host_stats.avg_encode_ms
        + report.metrics.network_ms as f64
        + report.metrics.decode_ms as f64
        + avg_render_ms;

    println!("=== TailDesk Loopback Latency Benchmark ({width}x{height}, {frames} frames) ===");
    println!("  Capture (synthetic): {:.2} ms", host_stats.avg_capture_ms);
    println!("  Encode  (openh264):  {:.2} ms", host_stats.avg_encode_ms);
    println!("  Network (QUIC/2):    {:.2} ms", report.metrics.network_ms);
    println!("  Decode  (openh264):  {:.2} ms", report.metrics.decode_ms);
    println!("  Render  (NV12->RGB): {:.2} ms", avg_render_ms);
    println!(
        "  Estimated E2E total: {:.2} ms (decoded {}/{frames} frames, {:.1} Mbps)",
        total_ms, report.frames_decoded, report.metrics.bitrate_mbps
    );
    Ok(())
}

async fn run_host(bind: SocketAddr, synthetic: bool, fps: u32) -> Result<()> {
    let id = DeviceIdentity::generate();
    let server = QuicServer::bind(bind, &id)?;
    println!(
        "td-cli host listening on {} (id: {}, fp: {})",
        server.local_addr()?,
        id.formatted_device_id(),
        server.cert_fingerprint()
    );
    if let Some(inc) = server.accept().await {
        let conn = inc.await?;
        let mut cap: Box<dyn td_capture::ScreenCapturer> = if synthetic {
            Box::new(SyntheticCapturer::new(1280, 720, fps))
        } else {
            td_capture::create_default_capturer()?
        };
        let mon = cap.monitors()?.into_iter().next().context("no monitors")?;
        let mut enc = OpenH264Encoder::new(mon.width, mon.height, 8_000, fps)?;
        let stats = run_host_video_loop(conn, cap.as_mut(), &mut enc, fps, None).await?;
        println!("host finished: {stats:?}");
    }
    Ok(())
}

async fn run_view(addr: SocketAddr, frames: u64) -> Result<()> {
    let client = QuicClient::new(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))?;
    let conn = client.connect(addr, FingerprintPolicy::AcceptAny).await?;
    let mut dec = OpenH264Decoder::new()?;
    let report = run_viewer_video_loop(
        conn,
        &mut dec,
        Some(frames),
        Duration::from_secs(5),
        |_nv12, _m| {},
    )
    .await?;
    println!(
        "view finished: decoded={} res={}x{} fps={:.1} rtt={:.2}ms",
        report.frames_decoded,
        report.last_width,
        report.last_height,
        report.metrics.fps,
        report.metrics.rtt_ms
    );
    Ok(())
}

async fn spawn_loopback_echo() -> Result<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let id = DeviceIdentity::generate();
    let server = QuicServer::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), &id)?;
    let addr = server.local_addr()?;
    let handle = tokio::spawn(async move {
        while let Some(inc) = server.accept().await {
            if let Ok(conn) = inc.await {
                tokio::spawn(async move {
                    while let Ok(dgram) = conn.read_datagram().await {
                        let _ = conn.send_datagram(dgram);
                    }
                });
            }
        }
    });
    Ok((addr, handle))
}

async fn run_ping(addr: Option<SocketAddr>, loopback: bool, count: u32) -> Result<()> {
    let (target, server_handle) = match (loopback, addr) {
        (false, Some(a)) => (a, None),
        _ => {
            let (a, h) = spawn_loopback_echo().await?;
            (a, Some(h))
        }
    };

    let client = QuicClient::new(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))?;
    let conn = client
        .connect_with_alpn(target, FingerprintPolicy::AcceptAny, ALPN_PROBE)
        .await
        .context("QUIC connect failed")?;

    let mut rtts_us = Vec::with_capacity(count as usize);
    for seq in 0..count {
        let payload = Bytes::from(seq.to_be_bytes().to_vec());
        let t0 = Instant::now();
        conn.send_datagram(payload)?;
        let echoed = tokio::time::timeout(Duration::from_secs(2), conn.read_datagram()).await??;
        let rtt_us = t0.elapsed().as_micros() as u64;
        if echoed.len() == 4 {
            rtts_us.push(rtt_us);
            println!("seq={seq} rtt={:.3} ms", rtt_us as f64 / 1000.0);
        }
    }

    rtts_us.sort_unstable();
    let avg_ms = (rtts_us.iter().sum::<u64>() as f64 / rtts_us.len().max(1) as f64) / 1000.0;
    let p99_ms = rtts_us[(rtts_us.len().saturating_sub(1) * 99) / 100] as f64 / 1000.0;
    println!(
        "ping summary: sent={count} recv={} avg={avg_ms:.3} ms p99={p99_ms:.3} ms",
        rtts_us.len()
    );

    conn.close(0u32.into(), b"done");
    if let Some(h) = server_handle {
        h.abort();
    }
    Ok(())
}

async fn run_bench_net(addr: Option<SocketAddr>, loopback: bool, seconds: u64) -> Result<()> {
    let (target, server_handle) = match (loopback, addr) {
        (false, Some(a)) => (a, None),
        _ => {
            let id = DeviceIdentity::generate();
            let server =
                QuicServer::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), &id)?;
            let a = server.local_addr()?;
            let h = tokio::spawn(async move {
                if let Some(inc) = server.accept().await {
                    if let Ok(conn) = inc.await {
                        while conn.read_datagram().await.is_ok() {}
                    }
                }
            });
            (a, Some(h))
        }
    };

    let client = QuicClient::new(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))?;
    let conn = client
        .connect_with_alpn(target, FingerprintPolicy::AcceptAny, ALPN_PROBE)
        .await?;

    let max_dgram = conn.max_datagram_size().unwrap_or(1150).min(1200);
    let payload = Bytes::from(vec![0x5Au8; max_dgram]);
    let deadline = Instant::now() + Duration::from_secs(seconds.max(1));
    let start = Instant::now();
    let mut sent_bytes: u64 = 0;
    let mut sent_pkts: u64 = 0;

    while Instant::now() < deadline {
        if conn.send_datagram(payload.clone()).is_ok() {
            sent_bytes += max_dgram as u64;
            sent_pkts += 1;
        }
        if sent_pkts.is_multiple_of(256) {
            tokio::task::yield_now().await;
        }
    }

    let elapsed = start.elapsed().as_secs_f64();
    let mbps = (sent_bytes as f64 * 8.0) / (elapsed * 1_000_000.0);
    let rtt_ms = conn.rtt().as_secs_f64() * 1000.0;
    println!(
        "bench-net: duration={elapsed:.2}s packets={sent_pkts} dgram_size={max_dgram}B throughput={mbps:.1} Mbps rtt={rtt_ms:.3} ms"
    );

    conn.close(0u32.into(), b"done");
    if let Some(h) = server_handle {
        h.abort();
    }
    Ok(())
}
