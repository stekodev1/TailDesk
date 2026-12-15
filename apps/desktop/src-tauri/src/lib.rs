use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use td_capture::{CapturedFrame, FrameData, PixelFormat};
use td_codec::{detect_available_encoders, DetectedEncoder, OpenH264Encoder, VideoEncoder};
use td_common::config::IncomingPolicy;
use td_common::{brand, AppConfig, AppPaths};
use td_crypto::{hash_password, verify_password, AuthRateLimiter, DeviceIdentity};
use td_discovery::{
    is_allowed_listen_ip, is_private_lan_ip, is_tailscale_ip, local_lan_ipv4,
    query_tailscale_status, DiscoveredPeer, RouteKind, TailscaleSummary,
};
use td_proto::v1::{
    clipboard_message::Content as ClipContent, envelope::Msg, input_event::Ev, AuthMethod,
    AuthRequest, AuthResult, ChatMessage, ClipboardMessage, Envelope, InputEvent, Key, Monitor,
    MonitorList, MouseButton, MouseMoveAbs, MouseWheel, ReleaseAll, SelectMonitor, SetQuality,
    TextInput,
};
use td_transport::{
    open_input_stream, recv_proto, send_proto, FingerprintPolicy, QuicClient, QuicServer,
};
use tokio::sync::mpsc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const LAN_DISCOVERY_PORT: u16 = 47801;
const MAX_REMOTE_FILE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDeviceInfo {
    pub app_name: String,
    pub version: String,
    pub device_id: String,
    pub formatted_id: String,
    pub device_name: String,
    pub fingerprint: String,
    pub port: u16,
    pub tailscale_ip: Option<String>,
    pub lan_ip: Option<String>,
    pub tailscale_installed: bool,
    pub tailscale_running: bool,
    pub tailnet_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemPermissions {
    pub os: String,
    pub screen_recording: bool,
    pub accessibility: bool,
    pub firewall_rule_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirEntryInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteDirResponse {
    pub path: String,
    pub entries: Vec<DirEntryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteMonitorInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceModules {
    pub screen: bool,
    pub kvm: bool,
    pub clipboard: bool,
    pub files: bool,
    pub audio: bool,
}

impl Default for DeviceModules {
    fn default() -> Self {
        Self {
            screen: true,
            kvm: false,
            clipboard: true,
            files: true,
            audio: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    pub os: String,
    pub ip: String,
    pub port: u16,
    pub paired_at_unix: u64,
    pub modules: DeviceModules,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressBookEntry {
    pub id: String,
    pub address: String,
    pub alias: String,
    pub os: String,
    pub favorite: bool,
    pub tags: Vec<String>,
    pub permission_profile: String,
    pub last_connected_unix: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentPeerRecord {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub os: String,
    pub route: String,
    pub last_connected_unix: u64,
}

#[derive(Debug, Clone, Serialize)]
struct AudioEventPayload {
    sample_rate: u32,
    channels: u32,
    pcm_b64: String,
}

#[derive(Debug, Clone, Serialize)]
struct NalPayload {
    width: u32,
    height: u32,
    is_keyframe: bool,
    fps: f32,
    rtt_ms: f32,
    bitrate_mbps: f32,
    nal_b64: String,
}

#[derive(Debug, Clone, Serialize)]
struct ChatEventPayload {
    sender: String,
    text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum RemoteFileRequest {
    ListDir {
        path: Option<String>,
    },
    Download {
        path: String,
    },
    Upload {
        remote_dir: String,
        file_name: String,
        data_b64: String,
    },
    ExecShell {
        command: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum RemoteFileResponse {
    Dir {
        path: String,
        entries: Vec<DirEntryInfo>,
    },
    FileData {
        file_name: String,
        data_b64: String,
    },
    Uploaded {
        saved_path: String,
    },
    ShellOutput {
        stdout: String,
        stderr: String,
        exit_code: i32,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellOutputInfo {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

#[derive(Debug, Clone, Serialize)]
struct ClipboardEventPayload {
    text: String,
    from: String,
}

#[derive(Debug, Clone)]
struct HostStreamControl {
    max_width: u32,
    bitrate_kbps: u32,
    target_fps: u32,
    monitor_id: u32,
    force_idr: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalMonitorInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenShareState {
    pub active: bool,
    pub monitor_id: u32,
    pub share_audio: bool,
    pub view_only: bool,
}

impl Default for ScreenShareState {
    fn default() -> Self {
        Self {
            active: false,
            monitor_id: 0,
            share_audio: true,
            view_only: true,
        }
    }
}

impl Default for HostStreamControl {
    fn default() -> Self {
        Self {
            max_width: 1920,
            bitrate_kbps: 10_000,
            target_fps: 60,
            monitor_id: 0,
            force_idr: true,
        }
    }
}

struct ActiveViewerSession {
    conn: quinn::Connection,
    peer_ip: String,
    peer_name: String,
    input_tx: mpsc::UnboundedSender<InputEvent>,
    ctrl_tx: mpsc::UnboundedSender<Envelope>,
    kvm_stop: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeskLinkStatus {
    pub connected: bool,
    pub peer_ip: Option<String>,
    pub peer_name: Option<String>,
    pub kvm_enabled: bool,
    pub kvm_edge: String,
    pub kvm_locked: bool,
    pub kvm_resistance_ms: u32,
    pub kvm_speed_pct: u32,
}

#[derive(Debug, Clone, Serialize)]
struct KvmStatePayload {
    remote_active: bool,
}

struct CachedTailscale {
    fetched_at: Instant,
    summary: TailscaleSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LanBeacon {
    device_id: String,
    name: String,
    os: String,
    lan_ip: Option<String>,
    tailscale_ip: Option<String>,
    port: u16,
    #[serde(default)]
    code_hint: Option<String>,
}

fn pairing_code_hint(code: &str) -> String {
    let clean: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    td_crypto::fingerprint_from_bytes(format!("taildesk-pair-hint-v1:{clean}").as_bytes())
}

pub struct AppState {
    pub paths: AppPaths,
    pub identity: DeviceIdentity,
    pub config: Arc<Mutex<AppConfig>>,
    pub address_book: Mutex<Vec<AddressBookEntry>>,
    pub recent_peers: Mutex<Vec<RecentPeerRecord>>,
    pub paired_devices: Mutex<Vec<PairedDevice>>,
    pub pairing_code: Arc<Mutex<String>>,
    pub kvm_settings: Arc<Mutex<td_input::kvm::KvmSettings>>,
    pub screen_share: Arc<Mutex<ScreenShareState>>,
    active_viewer: Arc<Mutex<Option<ActiveViewerSession>>>,
    tailscale_cache: Arc<Mutex<Option<CachedTailscale>>>,
    lan_peers: Arc<Mutex<HashMap<String, (Instant, LanBeacon)>>>,
}

fn generate_6_digit_code() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(123456, |d| d.subsec_nanos() as u64 ^ d.as_secs());
    let num = (nanos % 900_000) + 100_000;
    let s = format!("{num:06}");
    format!("{} {}", &s[0..3], &s[3..6])
}

fn handle_host_annotation(app: &AppHandle, payload: &str) {
    let is_clear = payload.contains("\"clear\"");
    if is_clear {
        let _ = app.emit("host-annotation", payload.to_string());
        if let Some(win) = app.get_webview_window("annotation-overlay") {
            let _ = win.close();
        }
        return;
    }

    if app.get_webview_window("annotation-overlay").is_none() {
        if let Ok(win) = WebviewWindowBuilder::new(
            app,
            "annotation-overlay",
            WebviewUrl::App("index.html?overlay=annotations".into()),
        )
        .title("TailDesk Annotations")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .fullscreen(true)
        .skip_taskbar(true)
        .focused(false)
        .build()
        {
            let _ = win.set_ignore_cursor_events(true);
            // Emit after brief delay so the overlay webview finishes mounting its listener
            let app_delayed = app.clone();
            let payload_delayed = payload.to_string();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(350)).await;
                let _ = app_delayed.emit("host-annotation", payload_delayed);
            });
        }
    }
    let _ = app.emit("host-annotation", payload.to_string());
}

fn read_os_clipboard_text() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("/usr/bin/pbpaste").output().ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).to_string();
            if !s.is_empty() && s.len() <= 65_536 {
                return Some(s);
            }
        }
        None
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Get-Clipboard -Raw",
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            if !s.is_empty() && s.len() <= 65_536 {
                return Some(s);
            }
        }
        None
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

fn write_os_clipboard_text(text: &str) {
    #[cfg(any(windows, target_os = "macos"))]
    use std::io::Write;
    #[cfg(target_os = "macos")]
    {
        if let Ok(mut child) = Command::new("/usr/bin/pbcopy")
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("clip");
        cmd.stdin(std::process::Stdio::piped());
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(mut child) = cmd.spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = text;
    }
}

impl AppState {
    fn address_book_path(&self) -> PathBuf {
        self.paths.data_dir.join("address_book.json")
    }

    fn recent_peers_path(&self) -> PathBuf {
        self.paths.data_dir.join("recent_peers.json")
    }

    fn paired_devices_path(&self) -> PathBuf {
        self.paths.data_dir.join("paired_devices.json")
    }

    fn load_or_init() -> Self {
        let paths = AppPaths::resolve().unwrap_or_else(|_| AppPaths::from_root("."));
        let _ = paths.ensure_all();
        let identity = DeviceIdentity::load_or_create(&paths.data_dir.join("identity.key"))
            .unwrap_or_else(|_| DeviceIdentity::generate());
        let config = AppConfig::load_or_default(&paths.config_file()).unwrap_or_default();
        let ab_path = paths.data_dir.join("address_book.json");
        let address_book = std::fs::read_to_string(&ab_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<AddressBookEntry>>(&s).ok())
            .unwrap_or_default();
        let recent_path = paths.data_dir.join("recent_peers.json");
        let recent_peers = std::fs::read_to_string(&recent_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<RecentPeerRecord>>(&s).ok())
            .unwrap_or_default();
        let paired_path = paths.data_dir.join("paired_devices.json");
        let paired_devices = std::fs::read_to_string(&paired_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<PairedDevice>>(&s).ok())
            .unwrap_or_default();

        Self {
            paths,
            identity,
            config: Arc::new(Mutex::new(config)),
            address_book: Mutex::new(address_book),
            recent_peers: Mutex::new(recent_peers),
            paired_devices: Mutex::new(paired_devices),
            pairing_code: Arc::new(Mutex::new(generate_6_digit_code())),
            kvm_settings: Arc::new(Mutex::new(td_input::kvm::KvmSettings::default())),
            screen_share: Arc::new(Mutex::new(ScreenShareState::default())),
            active_viewer: Arc::new(Mutex::new(None)),
            tailscale_cache: Arc::new(Mutex::new(None)),
            lan_peers: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

async fn get_tailscale_cached(cache: Arc<Mutex<Option<CachedTailscale>>>) -> TailscaleSummary {
    {
        let guard = cache.lock().expect("ts cache lock");
        if let Some(ref c) = *guard {
            if c.fetched_at.elapsed() < Duration::from_secs(3) {
                return c.summary.clone();
            }
        }
    }
    let summary = tokio::task::spawn_blocking(query_tailscale_status)
        .await
        .unwrap_or(TailscaleSummary {
            installed: false,
            running: false,
            self_ip: None,
            tailnet_name: None,
            peers: Vec::new(),
        });
    let mut guard = cache.lock().expect("ts cache lock");
    *guard = Some(CachedTailscale {
        fetched_at: Instant::now(),
        summary: summary.clone(),
    });
    summary
}

fn read_dir_entries(path: Option<String>) -> Result<(String, Vec<DirEntryInfo>), String> {
    let dir = match path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let canonical = dir.to_string_lossy().to_string();
    let entries = std::fs::read_dir(&dir).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for entry in entries.flatten().take(250) {
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size_bytes = meta.as_ref().map_or(0, |m| m.len());
        out.push(DirEntryInfo {
            name: entry.file_name().to_string_lossy().to_string(),
            path: entry.path().to_string_lossy().to_string(),
            is_dir,
            size_bytes,
        });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok((canonical, out))
}

/// Sharp 2x2 bilinear integer downscale of BGRA frame to max `max_w` with even dimensions for H.264.
/// Eliminates jagged/blurry text when scaling Mac Retina (3024x1964) or 1440p/4K Windows to 1080p.
fn downscale_if_needed(frame: CapturedFrame, max_w: u32) -> CapturedFrame {
    let w = frame.width;
    let h = frame.height;
    let target_w = if w > max_w { max_w & !1 } else { w & !1 };
    let target_h = if w > max_w {
        (((h as u64 * target_w as u64) / w.max(1) as u64) as u32) & !1
    } else {
        h & !1
    };
    if target_w == w && target_h == h {
        return frame;
    }
    let target_w = target_w.max(2);
    let target_h = target_h.max(2);

    let FrameData::Cpu { pixels, stride } = &frame.data;
    let mut out = vec![0u8; (target_w * target_h * 4) as usize];
    let stride_usize = *stride as usize;
    let max_sx = (w - 1) as usize;
    let max_sy = (h - 1) as usize;

    for oy in 0..target_h {
        let fy = ((oy as u64 * (h as u64) * 256) / target_h as u64) as usize;
        let y0 = (fy >> 8).min(max_sy);
        let y1 = (y0 + 1).min(max_sy);
        let wy = fy & 0xff;
        let iwy = 256 - wy;
        let row0 = y0 * stride_usize;
        let row1 = y1 * stride_usize;
        let dst_row = (oy * target_w * 4) as usize;

        for ox in 0..target_w {
            let fx = ((ox as u64 * (w as u64) * 256) / target_w as u64) as usize;
            let x0 = (fx >> 8).min(max_sx);
            let x1 = (x0 + 1).min(max_sx);
            let wx = fx & 0xff;
            let iwx = 256 - wx;

            let p00 = row0 + x0 * 4;
            let p10 = row0 + x1 * 4;
            let p01 = row1 + x0 * 4;
            let p11 = row1 + x1 * 4;
            let dp = dst_row + (ox as usize) * 4;

            if p11 + 4 <= pixels.len() && dp + 4 <= out.len() {
                let w00 = iwx * iwy;
                let w10 = wx * iwy;
                let w01 = iwx * wy;
                let w11 = wx * wy;
                for c in 0..3 {
                    let v = pixels[p00 + c] as usize * w00
                        + pixels[p10 + c] as usize * w10
                        + pixels[p01 + c] as usize * w01
                        + pixels[p11 + c] as usize * w11;
                    out[dp + c] = (v >> 16) as u8;
                }
                out[dp + 3] = 255;
            }
        }
    }
    CapturedFrame {
        seq: frame.seq,
        width: target_w,
        height: target_h,
        format: frame.format,
        capture_ts_us: frame.capture_ts_us,
        data: FrameData::Cpu {
            pixels: out,
            stride: target_w * 4,
        },
    }
}

async fn write_len_json<T: Serialize>(send: &mut quinn::SendStream, val: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(val).map_err(|e| e.to_string())?;
    let len = (bytes.len() as u32).to_be_bytes();
    send.write_all(&len).await.map_err(|e| e.to_string())?;
    send.write_all(&bytes).await.map_err(|e| e.to_string())?;
    Ok(())
}

async fn read_len_json<T: for<'de> Deserialize<'de>>(
    recv: &mut quinn::RecvStream,
) -> Result<T, String> {
    let mut len_buf = [0u8; 4];
    recv.read_exact(&mut len_buf)
        .await
        .map_err(|e| e.to_string())?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_REMOTE_FILE_BYTES + 1024 * 1024 {
        return Err("Mensaje remoto demasiado grande".into());
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await.map_err(|e| e.to_string())?;
    serde_json::from_slice(&buf).map_err(|e| e.to_string())
}

/// Zero-config LAN + Tailscale peer discovery over UDP 47801.
/// Sends directed subnet broadcasts from the real LAN NIC (avoiding WSL/Hyper-V/VirtualBox
/// virtual adapters on Windows) AND unicast beacons to Tailscale peers so both LAN and
/// Tailscale peers discover each other and resolve 6-digit pairing codes seamlessly.
fn spawn_lan_discovery(
    own_id: String,
    config: Arc<Mutex<AppConfig>>,
    pairing_code: Arc<Mutex<String>>,
    tailscale_cache: Arc<Mutex<Option<CachedTailscale>>>,
    lan_peers: Arc<Mutex<HashMap<String, (Instant, LanBeacon)>>>,
) {
    let own_id_rx = own_id.clone();
    let peers_rx = Arc::clone(&lan_peers);
    std::thread::spawn(move || {
        let Ok(sock) = UdpSocket::bind(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            LAN_DISCOVERY_PORT,
        )) else {
            return;
        };
        let _ = sock.set_broadcast(true);
        let mut buf = [0u8; 2048];
        while let Ok((n, src)) = sock.recv_from(&mut buf) {
            if let Ok(mut beacon) = serde_json::from_slice::<LanBeacon>(&buf[..n]) {
                if beacon.device_id == own_id_rx || beacon.device_id.is_empty() {
                    continue;
                }
                let src_ip = src.ip();
                if is_tailscale_ip(src_ip) {
                    beacon.tailscale_ip = Some(src_ip.to_string());
                } else if is_private_lan_ip(src_ip) && !src_ip.is_loopback() {
                    // Always prefer the real source IP we just received packets from on LAN
                    beacon.lan_ip = Some(src_ip.to_string());
                } else if beacon.lan_ip.is_none() {
                    beacon.lan_ip = Some(src_ip.to_string());
                }
                let mut map = peers_rx.lock().expect("lan peers lock");
                map.insert(beacon.device_id.clone(), (Instant::now(), beacon));
            }
        }
    });

    tauri::async_runtime::spawn(async move {
        let fallback_sock =
            UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)).ok();
        if let Some(ref s) = fallback_sock {
            let _ = s.set_broadcast(true);
        }
        let global_bcast = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), LAN_DISCOVERY_PORT);
        let os_name = if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(windows) {
            "windows"
        } else {
            "linux"
        };

        loop {
            let (name, port) = {
                let cfg = config.lock().expect("config lock");
                (cfg.device_name.clone(), cfg.network.port)
            };
            let code_hint = {
                let code = pairing_code.lock().expect("code lock").clone();
                Some(pairing_code_hint(&code))
            };
            let ts = get_tailscale_cached(Arc::clone(&tailscale_cache)).await;
            let lan_ip_opt = local_lan_ipv4();
            let beacon = LanBeacon {
                device_id: own_id.clone(),
                name,
                os: os_name.to_string(),
                lan_ip: lan_ip_opt.map(|ip| ip.to_string()),
                tailscale_ip: ts.self_ip.map(|ip| ip.to_string()),
                port,
                code_hint,
            };
            if let Ok(payload) = serde_json::to_vec(&beacon) {
                // 1. Bind directly to the real LAN IPv4 NIC so Windows/macOS never route
                //    broadcasts out WSL/Hyper-V/VirtualBox adapters.
                if let Some(IpAddr::V4(v4)) = lan_ip_opt {
                    let [a, b, c, _] = v4.octets();
                    let subnet_bcast = SocketAddr::new(
                        IpAddr::V4(Ipv4Addr::new(a, b, c, 255)),
                        LAN_DISCOVERY_PORT,
                    );
                    if let Ok(nic_sock) = UdpSocket::bind(SocketAddr::new(IpAddr::V4(v4), 0)) {
                        let _ = nic_sock.set_broadcast(true);
                        let _ = nic_sock.send_to(&payload, subnet_bcast);
                        let _ = nic_sock.send_to(&payload, global_bcast);
                    }
                }
                // 2. Fallback global broadcast
                if let Some(ref s) = fallback_sock {
                    let _ = s.send_to(&payload, global_bcast);
                    // 3. Direct unicast UDP 47801 to every Tailscale peer so 6-digit codes
                    //    and LAN/Tailscale metadata sync even across L3 / different networks.
                    for peer in &ts.peers {
                        if let Some(ts_ip) = peer.tailscale_ip {
                            let _ = s.send_to(&payload, SocketAddr::new(ts_ip, LAN_DISCOVERY_PORT));
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

/// Start the embedded QUIC host server on `:47800` with strict IP scope, incoming policy,
/// Argon2id auth + rate limiter, 60 FPS H.264 video stream (for WebCodecs GPU decoding),
/// live quality/monitor switching, and bidirectional remote file transfer.
fn spawn_embedded_host(
    app: AppHandle,
    identity: DeviceIdentity,
    config: Arc<Mutex<AppConfig>>,
    pairing_code: Arc<Mutex<String>>,
    screen_share: Arc<Mutex<ScreenShareState>>,
    port: u16,
) {
    tauri::async_runtime::spawn(async move {
        let bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port);
        let server = match QuicServer::bind(bind, &identity) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!(error = %e, port, "Failed to bind TailDesk QUIC host");
                return;
            }
        };
        tracing::info!(port, "TailDesk embedded QUIC host listening");
        let rate_limiter = Arc::new(Mutex::new(AuthRateLimiter::new()));

        while let Some(inc) = server.accept().await {
            let conn = match inc.await {
                Ok(c) => c,
                Err(_) => continue,
            };

            let remote_ip = conn.remote_address().ip();
            let cfg_snap = config.lock().expect("config lock").clone();

            if !is_allowed_listen_ip(remote_ip, cfg_snap.network.listen_scope) {
                tracing::warn!(%remote_ip, "Rejected connection from disallowed IP scope");
                conn.close(1u32.into(), b"ip_not_allowed");
                continue;
            }

            let app_clone = app.clone();
            let limiter = Arc::clone(&rate_limiter);
            let live_code = pairing_code.lock().expect("code lock").replace(' ', "");
            let share_snap = screen_share.lock().expect("share lock").clone();
            tokio::spawn(async move {
                // 1. Authenticate on bidirectional control stream #0 before granting access
                let Ok(Ok((mut ctrl_send, mut ctrl_recv))) =
                    tokio::time::timeout(Duration::from_secs(5), conn.accept_bi()).await
                else {
                    conn.close(2u32.into(), b"auth_timeout");
                    return;
                };

                let Ok(Ok(first_env)) = tokio::time::timeout(
                    Duration::from_secs(5),
                    recv_proto::<Envelope>(&mut ctrl_recv),
                )
                .await
                else {
                    conn.close(2u32.into(), b"auth_protocol_error");
                    return;
                };

                let submitted_pw = match first_env.msg {
                    Some(Msg::AuthRequest(req)) => {
                        String::from_utf8(req.spake2_msg).unwrap_or_default()
                    }
                    _ => {
                        conn.close(2u32.into(), b"auth_required");
                        return;
                    }
                };

                let peer_key = remote_ip.to_string();
                let clean_submitted = submitted_pw.replace(' ', "");
                let code_matches = !live_code.is_empty() && clean_submitted == live_code;
                let auth_result = if cfg_snap.security.incoming_policy == IncomingPolicy::Blocked {
                    AuthResult {
                        ok: false,
                        granted_permissions: None,
                        reason: "Este equipo ha bloqueado las conexiones entrantes.".into(),
                        retry_after_secs: 0,
                        attempts_remaining: 0,
                        remember_token: Vec::new(),
                    }
                } else if code_matches {
                    limiter
                        .lock()
                        .expect("limiter lock")
                        .record_success(&peer_key);
                    AuthResult {
                        ok: true,
                        granted_permissions: None,
                        reason: String::new(),
                        retry_after_secs: 0,
                        attempts_remaining: 5,
                        remember_token: Vec::new(),
                    }
                } else if cfg_snap.security.unattended_enabled {
                    if let Some(ref hash) = cfg_snap.security.unattended_password_hash {
                        let now = Instant::now();
                        let blocked_for = limiter
                            .lock()
                            .expect("limiter lock")
                            .check_blocked(&peer_key, now);
                        if let Some(rem) = blocked_for {
                            let secs = rem.as_secs().max(1);
                            AuthResult {
                                ok: false,
                                granted_permissions: None,
                                reason: format!(
                                    "Demasiados intentos fallidos. Espera {secs} s antes de reintentar."
                                ),
                                retry_after_secs: secs as u32,
                                attempts_remaining: 0,
                                remember_token: Vec::new(),
                            }
                        } else if submitted_pw.is_empty() {
                            AuthResult {
                                ok: false,
                                granted_permissions: None,
                                reason: "PASSWORD_REQUIRED".into(),
                                retry_after_secs: 0,
                                attempts_remaining: 5,
                                remember_token: Vec::new(),
                            }
                        } else if verify_password(&submitted_pw, hash).unwrap_or(false) {
                            limiter
                                .lock()
                                .expect("limiter lock")
                                .record_success(&peer_key);
                            AuthResult {
                                ok: true,
                                granted_permissions: None,
                                reason: String::new(),
                                retry_after_secs: 0,
                                attempts_remaining: 5,
                                remember_token: Vec::new(),
                            }
                        } else {
                            let (remaining, lockout) = limiter
                                .lock()
                                .expect("limiter lock")
                                .record_failure(&peer_key, now);
                            let reason = if let Some(dur) = lockout {
                                format!(
                                    "Contraseña incorrecta. Bloqueado durante {} s.",
                                    dur.as_secs()
                                )
                            } else {
                                format!("Contraseña incorrecta ({remaining} intentos restantes).")
                            };
                            AuthResult {
                                ok: false,
                                granted_permissions: None,
                                reason,
                                retry_after_secs: lockout.map_or(0, |d| d.as_secs() as u32),
                                attempts_remaining: remaining,
                                remember_token: Vec::new(),
                            }
                        }
                    } else {
                        AuthResult {
                            ok: false,
                            granted_permissions: None,
                            reason: "Acceso desatendido activado pero sin contraseña configurada."
                                .into(),
                            retry_after_secs: 0,
                            attempts_remaining: 0,
                            remember_token: Vec::new(),
                        }
                    }
                } else if cfg_snap.security.incoming_policy == IncomingPolicy::UnattendedOnly {
                    AuthResult {
                        ok: false,
                        granted_permissions: None,
                        reason: "Este equipo solo permite acceso desatendido con contraseña."
                            .into(),
                        retry_after_secs: 0,
                        attempts_remaining: 0,
                        remember_token: Vec::new(),
                    }
                } else {
                    AuthResult {
                        ok: true,
                        granted_permissions: None,
                        reason: String::new(),
                        retry_after_secs: 0,
                        attempts_remaining: 5,
                        remember_token: Vec::new(),
                    }
                };

                let auth_ok = auth_result.ok;
                let _ = send_proto(
                    &mut ctrl_send,
                    &Envelope {
                        msg: Some(Msg::AuthResult(auth_result)),
                    },
                )
                .await;

                if !auth_ok {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    conn.close(3u32.into(), b"auth_rejected");
                    return;
                }

                // Send MonitorList to viewer immediately
                let host_monitors: Vec<Monitor> = td_capture::create_default_capturer()
                    .ok()
                    .and_then(|c| c.monitors().ok())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|m| Monitor {
                        id: m.id,
                        name: m.name,
                        x: m.x,
                        y: m.y,
                        width: m.width,
                        height: m.height,
                        scale: m.scale,
                        refresh_hz: m.refresh_hz,
                        primary: m.primary,
                    })
                    .collect();
                let monitor_bounds_map: Vec<(u32, i32, i32, i32, i32)> = host_monitors
                    .iter()
                    .map(|m| (m.id, m.x, m.y, m.width as i32, m.height as i32))
                    .collect();
                let _ = send_proto(
                    &mut ctrl_send,
                    &Envelope {
                        msg: Some(Msg::MonitorList(MonitorList {
                            monitors: host_monitors,
                        })),
                    },
                )
                .await;

                let mut initial_ctrl = HostStreamControl::default();
                if share_snap.active {
                    initial_ctrl.monitor_id = share_snap.monitor_id;
                    initial_ctrl.max_width = 1920;
                    initial_ctrl.bitrate_kbps = 14_000;
                    initial_ctrl.target_fps = 60;
                }
                let stream_ctrl = Arc::new(Mutex::new(initial_ctrl));

                // 2. Input injection loop (Windows SendInput multi-monitor + macOS CGEvent)
                let input_conn = conn.clone();
                let input_ctrl = Arc::clone(&stream_ctrl);
                let block_input = share_snap.active && share_snap.view_only;
                tokio::spawn(async move {
                    if let Ok(mut recv) = input_conn.accept_uni().await {
                        #[cfg(windows)]
                        let mut injector = td_input::win_inject::WindowsInputInjector::new();
                        #[cfg(target_os = "macos")]
                        let mut injector = td_input::mac_inject::MacOsInputInjector::new();
                        #[cfg(windows)]
                        let mut last_mon_id = u32::MAX;

                        while let Ok(ev) = recv_proto::<InputEvent>(&mut recv).await {
                            if block_input {
                                continue;
                            }
                            #[cfg(windows)]
                            {
                                let cur_mon = input_ctrl.lock().expect("ctrl lock").monitor_id;
                                if cur_mon != last_mon_id {
                                    if let Some(&(_, mx, my, mw, mh)) = monitor_bounds_map
                                        .iter()
                                        .find(|(id, ..)| *id == cur_mon)
                                        .or_else(|| monitor_bounds_map.first())
                                    {
                                        injector.set_monitor_bounds(mx, my, mw, mh);
                                    }
                                    last_mon_id = cur_mon;
                                }
                            }
                            #[cfg(not(windows))]
                            {
                                let _ = (&input_ctrl, &monitor_bounds_map);
                            }
                            #[cfg(any(windows, target_os = "macos"))]
                            {
                                let _ = td_input::InputInjector::inject(&mut injector, &ev);
                            }
                            #[cfg(not(any(windows, target_os = "macos")))]
                            {
                                let _ = ev;
                            }
                        }
                    }
                });

                // 3. Control + Chat + Universal Clipboard loop on stream #0
                let ctrl_state = Arc::clone(&stream_ctrl);
                let host_last_clip = Arc::new(Mutex::new(String::new()));
                let clip_rx_ref = Arc::clone(&host_last_clip);
                let (host_ctrl_tx, mut host_ctrl_rx) = mpsc::unbounded_channel::<Envelope>();
                tokio::spawn(async move {
                    while let Some(msg) = host_ctrl_rx.recv().await {
                        if send_proto(&mut ctrl_send, &msg).await.is_err() {
                            break;
                        }
                    }
                });

                // Host Universal Clipboard watcher (polls every 800ms while session is alive)
                let clip_conn = conn.clone();
                let clip_tx = host_ctrl_tx.clone();
                let clip_watch_ref = Arc::clone(&host_last_clip);
                tokio::spawn(async move {
                    while clip_conn.close_reason().is_none() {
                        tokio::time::sleep(Duration::from_millis(800)).await;
                        if let Ok(Some(txt)) =
                            tokio::task::spawn_blocking(read_os_clipboard_text).await
                        {
                            let mut prev = clip_watch_ref.lock().expect("clip lock");
                            if *prev != txt {
                                *prev = txt.clone();
                                let _ = clip_tx.send(Envelope {
                                    msg: Some(Msg::Clipboard(ClipboardMessage {
                                        content: Some(ClipContent::Text(txt)),
                                    })),
                                });
                            }
                        }
                    }
                });

                tokio::spawn(async move {
                    while let Ok(env) = recv_proto::<Envelope>(&mut ctrl_recv).await {
                        match env.msg {
                            Some(Msg::Chat(c)) => {
                                if let Some(draw_payload) = c.text.strip_prefix("__TD_DRAW__:") {
                                    handle_host_annotation(&app_clone, draw_payload);
                                } else {
                                    let _ = app_clone.emit(
                                        "session-chat",
                                        ChatEventPayload {
                                            sender: c.sender.clone(),
                                            text: c.text.clone(),
                                        },
                                    );
                                }
                            }
                            Some(Msg::Clipboard(cb)) => {
                                if let Some(ClipContent::Text(txt)) = cb.content {
                                    let changed = {
                                        let mut prev = clip_rx_ref.lock().expect("clip lock");
                                        if *prev != txt {
                                            *prev = txt.clone();
                                            true
                                        } else {
                                            false
                                        }
                                    };
                                    if changed {
                                        let _ = tokio::task::spawn_blocking(move || {
                                            write_os_clipboard_text(&txt);
                                        })
                                        .await;
                                    }
                                }
                            }
                            Some(Msg::SetQuality(q)) => {
                                let mut s = ctrl_state.lock().expect("ctrl lock");
                                match q.quality {
                                    1 => {
                                        s.max_width = 1280;
                                        s.bitrate_kbps = 5_000;
                                        s.target_fps = 60;
                                    }
                                    3 => {
                                        s.max_width = 1920;
                                        s.bitrate_kbps = 18_000;
                                        s.target_fps = 60;
                                    }
                                    _ => {
                                        s.max_width = 1920;
                                        s.bitrate_kbps = 12_000;
                                        s.target_fps = 60;
                                    }
                                }
                                s.force_idr = true;
                            }
                            Some(Msg::SelectMonitor(m)) => {
                                let mut s = ctrl_state.lock().expect("ctrl lock");
                                s.monitor_id = m.monitor_id;
                                s.force_idr = true;
                            }
                            Some(Msg::RequestKeyframe(_)) => {
                                ctrl_state.lock().expect("ctrl lock").force_idr = true;
                            }
                            _ => {}
                        }
                    }
                    handle_host_annotation(&app_clone, r#"{"op":"clear"}"#);
                });

                // 4. Bidirectional Remote File Manager server (handles on-demand bi-streams)
                let file_conn = conn.clone();
                tokio::spawn(async move {
                    while let Ok((mut send, mut recv)) = file_conn.accept_bi().await {
                        tokio::spawn(async move {
                            let req = match read_len_json::<RemoteFileRequest>(&mut recv).await {
                                Ok(r) => r,
                                Err(_) => return,
                            };
                            let resp = tokio::task::spawn_blocking(move || match req {
                                RemoteFileRequest::ListDir { path } => match read_dir_entries(path)
                                {
                                    Ok((p, entries)) => {
                                        RemoteFileResponse::Dir { path: p, entries }
                                    }
                                    Err(message) => RemoteFileResponse::Error { message },
                                },
                                RemoteFileRequest::Download { path } => {
                                    match std::fs::metadata(&path) {
                                        Ok(m) if m.len() as usize > MAX_REMOTE_FILE_BYTES => {
                                            RemoteFileResponse::Error {
                                                message: "Archivo supera el límite de 64 MB."
                                                    .into(),
                                            }
                                        }
                                        Ok(_) => match std::fs::read(&path) {
                                            Ok(bytes) => {
                                                let file_name = Path::new(&path)
                                                    .file_name()
                                                    .map(|n| n.to_string_lossy().to_string())
                                                    .unwrap_or_else(|| "download.bin".into());
                                                RemoteFileResponse::FileData {
                                                    file_name,
                                                    data_b64:
                                                        base64::engine::general_purpose::STANDARD
                                                            .encode(bytes),
                                                }
                                            }
                                            Err(e) => RemoteFileResponse::Error {
                                                message: e.to_string(),
                                            },
                                        },
                                        Err(e) => RemoteFileResponse::Error {
                                            message: e.to_string(),
                                        },
                                    }
                                }
                                RemoteFileRequest::Upload {
                                    remote_dir,
                                    file_name,
                                    data_b64,
                                } => match base64::engine::general_purpose::STANDARD
                                    .decode(data_b64)
                                {
                                    Ok(bytes) => {
                                        let safe_name = Path::new(&file_name)
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| "upload.bin".into());
                                        let dest = PathBuf::from(&remote_dir).join(safe_name);
                                        match std::fs::write(&dest, bytes) {
                                            Ok(()) => RemoteFileResponse::Uploaded {
                                                saved_path: dest.to_string_lossy().to_string(),
                                            },
                                            Err(e) => RemoteFileResponse::Error {
                                                message: e.to_string(),
                                            },
                                        }
                                    }
                                    Err(e) => RemoteFileResponse::Error {
                                        message: e.to_string(),
                                    },
                                },
                                RemoteFileRequest::ExecShell { command } => {
                                    #[cfg(windows)]
                                    let out = {
                                        let mut cmd = Command::new("powershell");
                                        cmd.args([
                                            "-NoProfile",
                                            "-WindowStyle",
                                            "Hidden",
                                            "-Command",
                                            &command,
                                        ]);
                                        cmd.creation_flags(CREATE_NO_WINDOW);
                                        cmd.output()
                                    };
                                    #[cfg(not(windows))]
                                    let out =
                                        Command::new("/bin/zsh").args(["-c", &command]).output();

                                    match out {
                                        Ok(o) => RemoteFileResponse::ShellOutput {
                                            stdout: String::from_utf8_lossy(&o.stdout).to_string(),
                                            stderr: String::from_utf8_lossy(&o.stderr).to_string(),
                                            exit_code: o.status.code().unwrap_or(-1),
                                        },
                                        Err(e) => RemoteFileResponse::Error {
                                            message: e.to_string(),
                                        },
                                    }
                                }
                            })
                            .await
                            .unwrap_or_else(|e| {
                                RemoteFileResponse::Error {
                                    message: e.to_string(),
                                }
                            });
                            let _ = write_len_json(&mut send, &resp).await;
                            let _ = send.finish();
                        });
                    }
                });

                // 5. Dedicated OS threads for 60 FPS screen capture + real WASAPI system audio -> QUIC uni stream
                let video_conn = conn.clone();
                let Ok(mut video_send) = video_conn.open_uni().await else {
                    return;
                };
                let (frame_tx, mut frame_rx) =
                    tokio::sync::mpsc::channel::<(u8, u16, u16, Vec<u8>)>(16);
                let stop_conn = conn.clone();
                let vid_ctrl = Arc::clone(&stream_ctrl);
                let vid_tx = frame_tx.clone();

                // 5b. Real Windows WASAPI Loopback system audio capture (streams stereo PCM when enabled)
                #[cfg(windows)]
                {
                    let audio_enabled = share_snap.share_audio || cfg_snap.audio.enabled_by_default;
                    if audio_enabled {
                        let audio_stop = Arc::new(AtomicBool::new(false));
                        let audio_stop_watch = Arc::clone(&audio_stop);
                        let audio_conn_watch = conn.clone();
                        tokio::spawn(async move {
                            while audio_conn_watch.close_reason().is_none() {
                                tokio::time::sleep(Duration::from_millis(250)).await;
                            }
                            audio_stop_watch.store(true, Ordering::Relaxed);
                        });
                        let audio_tx = frame_tx.clone();
                        std::thread::spawn(move || {
                            if let Err(e) = td_audio::win_loopback::run_wasapi_loopback(
                                audio_stop,
                                move |chunk| {
                                    let sr_div = (chunk.sample_rate / 100) as u16;
                                    let _ = audio_tx.try_send((
                                        0xA1u8,
                                        sr_div,
                                        chunk.channels,
                                        chunk.pcm_i16_le,
                                    ));
                                },
                            ) {
                                tracing::warn!(error = %e, "WASAPI loopback audio unavailable");
                            }
                        });
                    }
                }
                drop(frame_tx);

                std::thread::spawn(move || {
                    let mut cap = match td_capture::create_default_capturer() {
                        Ok(c) => c,
                        Err(e) => {
                            tracing::error!(error = %e, "Host screen capturer unavailable");
                            return;
                        }
                    };
                    let mut enc: Option<(u32, u32, u32, OpenH264Encoder)> = None;
                    let mut active_mon = 0u32;
                    let mut frame_count = 0u64;

                    while stop_conn.close_reason().is_none() {
                        let (max_w, bitrate_kbps, target_fps, want_mon, want_idr) = {
                            let mut s = vid_ctrl.lock().expect("ctrl lock");
                            let idr = s.force_idr;
                            s.force_idr = false;
                            (s.max_width, s.bitrate_kbps, s.target_fps, s.monitor_id, idr)
                        };

                        if want_mon != active_mon {
                            let _ = cap.select(want_mon);
                            active_mon = want_mon;
                        }

                        let frame_interval =
                            Duration::from_secs_f64(1.0 / target_fps.max(15) as f64);
                        let t0 = Instant::now();
                        let raw_frame = match cap.next_frame(frame_interval) {
                            Ok(Some(f)) => f,
                            Ok(None) => {
                                std::thread::sleep(Duration::from_millis(2));
                                continue;
                            }
                            Err(e) => {
                                tracing::warn!(error = %e, "Capture error, attempting fallback");
                                #[cfg(windows)]
                                {
                                    if let Ok(gdi) = td_capture::win_gdi::GdiCapturer::new() {
                                        cap = Box::new(gdi);
                                        continue;
                                    }
                                }
                                std::thread::sleep(Duration::from_millis(60));
                                continue;
                            }
                        };

                        let scaled = downscale_if_needed(raw_frame, max_w);
                        let (w, h) = (scaled.width, scaled.height);
                        if w < 16 || h < 16 || scaled.format != PixelFormat::Bgra8 {
                            continue;
                        }

                        let need_new = enc.as_ref().is_none_or(|(ew, eh, eb, _)| {
                            *ew != w || *eh != h || *eb != bitrate_kbps
                        });
                        if need_new {
                            match OpenH264Encoder::new(w, h, bitrate_kbps, target_fps) {
                                Ok(new_enc) => {
                                    enc = Some((w, h, bitrate_kbps, new_enc));
                                    frame_count = 0;
                                }
                                Err(e) => {
                                    tracing::error!(error = %e, w, h, "OpenH264 init failed");
                                    return;
                                }
                            }
                        }

                        let force_idr = want_idr || frame_count.is_multiple_of(120);
                        if let Some((_, _, _, ref mut encoder)) = enc {
                            if let Ok(chunks) = encoder.encode(&scaled, force_idr) {
                                for chunk in chunks {
                                    if !chunk.data.is_empty() {
                                        let _ = vid_tx.try_send((
                                            u8::from(chunk.is_keyframe || force_idr),
                                            w as u16,
                                            h as u16,
                                            chunk.data,
                                        ));
                                        frame_count += 1;
                                    }
                                }
                            }
                        }

                        let spent = t0.elapsed();
                        if spent < frame_interval {
                            std::thread::sleep(frame_interval - spent);
                        }
                    }
                });

                // Async writer draining H.264 NAL units + WASAPI audio chunks onto the reliable QUIC uni stream
                // Header: [flags: u8][w_or_sr100: u16 BE][h_or_ch: u16 BE][len: u32 BE] (9 bytes)
                tokio::spawn(async move {
                    while let Some((flags, w, h, payload)) = frame_rx.recv().await {
                        let mut hdr = [0u8; 9];
                        hdr[0] = flags;
                        hdr[1..3].copy_from_slice(&w.to_be_bytes());
                        hdr[3..5].copy_from_slice(&h.to_be_bytes());
                        hdr[5..9].copy_from_slice(&(payload.len() as u32).to_be_bytes());
                        if video_send.write_all(&hdr).await.is_err() {
                            break;
                        }
                        if video_send.write_all(&payload).await.is_err() {
                            break;
                        }
                    }
                });
            });
        }
    });
}

#[tauri::command]
async fn get_system_permissions() -> SystemPermissions {
    tokio::task::spawn_blocking(|| {
        #[cfg(target_os = "macos")]
        {
            SystemPermissions {
                os: "macos".into(),
                screen_recording: td_input::mac_inject::has_screen_recording_permission(),
                accessibility: td_input::mac_inject::has_accessibility_permission(),
                firewall_rule_ok: true,
            }
        }
        #[cfg(windows)]
        {
            let mut cmd = Command::new("netsh");
            cmd.args([
                "advfirewall",
                "firewall",
                "show",
                "rule",
                "name=TailDesk QUIC (UDP 47800)",
            ]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            let fw_ok = cmd
                .output()
                .map(|o| {
                    if !o.status.success() {
                        return false;
                    }
                    let txt = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
                    txt.contains("any")
                        || txt.contains("cualquiera")
                        || txt.contains("public")
                        || txt.contains("pública")
                        || txt.contains("p\u{fffd}blica")
                })
                .unwrap_or(false);
            SystemPermissions {
                os: "windows".into(),
                screen_recording: true,
                accessibility: true,
                firewall_rule_ok: fw_ok,
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            SystemPermissions {
                os: "linux".into(),
                screen_recording: true,
                accessibility: true,
                firewall_rule_ok: true,
            }
        }
    })
    .await
    .unwrap_or(SystemPermissions {
        os: "unknown".into(),
        screen_recording: true,
        accessibility: true,
        firewall_rule_ok: true,
    })
}

#[tauri::command]
fn open_permission_settings(kind: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let url = match kind.as_str() {
            "screen" => {
                let _ = td_input::mac_inject::request_screen_recording_permission();
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
            "accessibility" => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            _ => "x-apple.systempreferences:com.apple.preference.security",
        };
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(windows)]
    {
        if kind == "firewall" {
            let cmd = "netsh advfirewall firewall delete rule name=\"TailDesk QUIC (UDP 47800)\" >nul 2>&1 & netsh advfirewall firewall add rule name=\"TailDesk QUIC (UDP 47800)\" dir=in action=allow protocol=UDP localport=47800-47801 profile=any";
            let mut ps = Command::new("powershell");
            ps.args([
                "-WindowStyle",
                "Hidden",
                "-Command",
                &format!(
                    "Start-Process cmd -ArgumentList '/c {cmd}' -Verb RunAs -WindowStyle Hidden"
                ),
            ]);
            ps.creation_flags(CREATE_NO_WINDOW);
            ps.spawn().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = kind;
        Ok(())
    }
}

#[tauri::command]
async fn list_local_dir(path: Option<String>) -> Result<Vec<DirEntryInfo>, String> {
    tokio::task::spawn_blocking(move || read_dir_entries(path).map(|(_, entries)| entries))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_default_dir() -> String {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|p| PathBuf::from(p).to_string_lossy().to_string())
        .unwrap_or_else(|| ".".into())
}

#[tauri::command]
fn set_unattended_password(state: State<'_, AppState>, password: String) -> Result<(), String> {
    if password.len() < 8 {
        return Err("La contraseña debe tener al menos 8 caracteres".into());
    }
    let hash = hash_password(&password).map_err(|e| e.to_string())?;
    let mut cfg = state.config.lock().expect("config lock");
    cfg.security.unattended_enabled = true;
    cfg.security.unattended_password_hash = Some(hash);
    cfg.save(&state.paths.config_file())
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn disable_unattended_password(state: State<'_, AppState>) -> Result<(), String> {
    let mut cfg = state.config.lock().expect("config lock");
    cfg.security.unattended_enabled = false;
    cfg.security.unattended_password_hash = None;
    cfg.save(&state.paths.config_file())
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Race candidate IPs using Happy Eyeballs (LAN first, then Tailscale 150 ms later).
/// Returns the first QUIC connection that succeeds so stale Tailscale IPs never block LAN
/// connections and vice versa.
async fn connect_quic_happy_eyeballs(
    mut candidates: Vec<IpAddr>,
    port: u16,
) -> Result<(quinn::Connection, IpAddr), String> {
    // Deduplicate while sorting private LAN IPs before Tailscale IPs
    candidates.sort_by_key(|ip| {
        if is_private_lan_ip(*ip) && !is_tailscale_ip(*ip) {
            0u8
        } else if is_tailscale_ip(*ip) {
            1u8
        } else {
            2u8
        }
    });
    candidates.dedup();
    if candidates.is_empty() {
        return Err("No hay ninguna dirección IP válida para conectar.".into());
    }

    let mut set = tokio::task::JoinSet::new();
    for (idx, ip) in candidates.iter().copied().enumerate() {
        let remote = SocketAddr::new(ip, port);
        set.spawn(async move {
            if idx > 0 {
                tokio::time::sleep(Duration::from_millis(150 * idx as u64)).await;
            }
            let client = QuicClient::new(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
                .map_err(|e| format!("{remote}: {e}"))?;
            let conn = tokio::time::timeout(
                Duration::from_secs(5),
                client.connect(remote, FingerprintPolicy::AcceptAny),
            )
            .await
            .map_err(|_| format!("Tiempo de espera agotado en {remote}"))?
            .map_err(|e| format!("{remote}: {e}"))?;
            Ok::<(quinn::Connection, IpAddr), String>((conn, ip))
        });
    }

    let mut errors = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok((conn, ip))) => {
                set.abort_all();
                return Ok((conn, ip));
            }
            Ok(Err(e)) => errors.push(e),
            Err(e) => errors.push(e.to_string()),
        }
    }

    let tried = candidates
        .iter()
        .map(|ip| format!("{ip}:{port}"))
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "No se pudo conectar ({tried}). Asegúrate de que TailDesk está abierto en el otro equipo y el puerto UDP {port} está permitido."
    ))
}

fn collect_candidate_ips(
    state: &AppState,
    primary_ip: &str,
    alt_ips: Option<Vec<String>>,
) -> Vec<IpAddr> {
    let mut out = Vec::new();
    let trimmed = primary_ip.trim();
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        out.push(ip);
    }
    if let Some(alts) = alt_ips {
        for raw in alts {
            if let Ok(ip) = raw.trim().parse::<IpAddr>() {
                out.push(ip);
            }
        }
    }
    // Enrich with live LAN beacons that match by IP, device_id, or name
    let peers = state.lan_peers.lock().expect("lan peers lock");
    for (_, beacon) in peers.values() {
        let matches = beacon.lan_ip.as_deref() == Some(trimmed)
            || beacon.tailscale_ip.as_deref() == Some(trimmed)
            || beacon.device_id == trimmed
            || beacon.name.eq_ignore_ascii_case(trimmed);
        if matches {
            if let Some(ip) = beacon.lan_ip.as_deref().and_then(|s| s.parse().ok()) {
                out.push(ip);
            }
            if let Some(ip) = beacon.tailscale_ip.as_deref().and_then(|s| s.parse().ok()) {
                out.push(ip);
            }
        }
    }
    out
}

#[tauri::command]
async fn connect_session(
    app: AppHandle,
    state: State<'_, AppState>,
    ip: String,
    alt_ips: Option<Vec<String>>,
    port: u16,
    password: Option<String>,
) -> Result<(), String> {
    let candidates = collect_candidate_ips(&state, &ip, alt_ips);
    let (conn, _connected_ip) = connect_quic_happy_eyeballs(candidates, port).await?;

    // 1. Authenticate over control stream #0 (TLS 1.3 encrypted)
    let (mut ctrl_send, mut ctrl_recv) = conn
        .open_bi()
        .await
        .map_err(|e| format!("No se pudo abrir canal de control: {e}"))?;

    send_proto(
        &mut ctrl_send,
        &Envelope {
            msg: Some(Msg::AuthRequest(AuthRequest {
                method: AuthMethod::AuthPake as i32,
                spake2_msg: password.unwrap_or_default().into_bytes(),
                session_token: Vec::new(),
                requested_permissions: None,
            })),
        },
    )
    .await
    .map_err(|e| format!("Error enviando autenticación: {e}"))?;

    let auth_env = tokio::time::timeout(
        Duration::from_secs(6),
        recv_proto::<Envelope>(&mut ctrl_recv),
    )
    .await
    .map_err(|_| "Tiempo de espera agotado esperando respuesta de autenticación.".to_string())?
    .map_err(|e| format!("Error leyendo respuesta de autenticación: {e}"))?;

    match auth_env.msg {
        Some(Msg::AuthResult(res)) if res.ok => {}
        Some(Msg::AuthResult(res)) => {
            conn.close(0u32.into(), b"auth_failed");
            return Err(if res.reason.is_empty() {
                "Acceso denegado por el equipo remoto.".into()
            } else {
                res.reason
            });
        }
        _ => {
            conn.close(0u32.into(), b"auth_unexpected");
            return Err("Respuesta inesperada del equipo remoto.".into());
        }
    }

    let mut input_send = open_input_stream(&conn)
        .await
        .map_err(|e| format!("No se pudo abrir canal de entrada: {e}"))?;

    let (input_tx, mut input_rx) = mpsc::unbounded_channel::<InputEvent>();
    tokio::spawn(async move {
        while let Some(ev) = input_rx.recv().await {
            if send_proto(&mut input_send, &ev).await.is_err() {
                break;
            }
        }
    });

    // Control + Chat + Universal Clipboard bidirectional stream #0
    let (ctrl_tx, mut ctrl_rx) = mpsc::unbounded_channel::<Envelope>();
    tokio::spawn(async move {
        while let Some(msg) = ctrl_rx.recv().await {
            if send_proto(&mut ctrl_send, &msg).await.is_err() {
                break;
            }
        }
    });

    // Viewer Universal Clipboard sync (automatic copy on Windows -> paste on Mac & vice versa)
    let viewer_last_clip = Arc::new(Mutex::new(String::new()));
    let v_clip_watch = Arc::clone(&viewer_last_clip);
    let v_clip_conn = conn.clone();
    let v_clip_tx = ctrl_tx.clone();
    tokio::spawn(async move {
        while v_clip_conn.close_reason().is_none() {
            tokio::time::sleep(Duration::from_millis(800)).await;
            if let Ok(Some(txt)) = tokio::task::spawn_blocking(read_os_clipboard_text).await {
                let mut prev = v_clip_watch.lock().expect("clip lock");
                if *prev != txt {
                    *prev = txt.clone();
                    let _ = v_clip_tx.send(Envelope {
                        msg: Some(Msg::Clipboard(ClipboardMessage {
                            content: Some(ClipContent::Text(txt)),
                        })),
                    });
                }
            }
        }
    });

    let app_ctrl = app.clone();
    let v_clip_rx = Arc::clone(&viewer_last_clip);
    tokio::spawn(async move {
        while let Ok(env) = recv_proto::<Envelope>(&mut ctrl_recv).await {
            match env.msg {
                Some(Msg::Chat(c)) => {
                    let _ = app_ctrl.emit(
                        "session-chat",
                        ChatEventPayload {
                            sender: c.sender,
                            text: c.text,
                        },
                    );
                }
                Some(Msg::Clipboard(cb)) => {
                    if let Some(ClipContent::Text(txt)) = cb.content {
                        let changed = {
                            let mut prev = v_clip_rx.lock().expect("clip lock");
                            if *prev != txt {
                                *prev = txt.clone();
                                true
                            } else {
                                false
                            }
                        };
                        if changed {
                            let emit_txt = txt.clone();
                            let _ = tokio::task::spawn_blocking(move || {
                                write_os_clipboard_text(&txt);
                            })
                            .await;
                            let _ = app_ctrl.emit(
                                "session-clipboard-text",
                                ClipboardEventPayload {
                                    text: emit_txt,
                                    from: "remote".into(),
                                },
                            );
                        }
                    }
                }
                Some(Msg::MonitorList(list)) => {
                    let monitors: Vec<RemoteMonitorInfo> = list
                        .monitors
                        .into_iter()
                        .map(|m| RemoteMonitorInfo {
                            id: m.id,
                            name: m.name,
                            width: m.width,
                            height: m.height,
                            primary: m.primary,
                        })
                        .collect();
                    let _ = app_ctrl.emit("session-monitors", monitors);
                }
                _ => {}
            }
        }
    });

    let kvm_stop = Arc::new(AtomicBool::new(false));
    {
        let mut guard = state.active_viewer.lock().expect("viewer lock");
        if let Some(prev) = guard.take() {
            prev.kvm_stop.store(true, Ordering::Relaxed);
            prev.conn.close(0u32.into(), b"reconnect");
        }
        *guard = Some(ActiveViewerSession {
            conn: conn.clone(),
            peer_ip: ip.clone(),
            peer_name: ip.clone(),
            input_tx: input_tx.clone(),
            ctrl_tx,
            kvm_stop: Arc::clone(&kvm_stop),
        });
    }

    // Start real 125 Hz edge-crossing KVM engine on dedicated OS thread (active when enabled)
    let kvm_cfg = Arc::clone(&state.kvm_settings);
    let kvm_app = app.clone();
    std::thread::spawn(move || {
        td_input::kvm::run_kvm_edge_loop(
            kvm_stop,
            kvm_cfg,
            move |ev| {
                let _ = input_tx.send(ev);
            },
            move |remote_active| {
                let _ = kvm_app.emit("kvm-state", KvmStatePayload { remote_active });
            },
        );
    });

    // Receive raw H.264 Annex-B NAL units from host's reliable uni stream -> emit directly
    // to WebCodecs GPU VideoDecoder in SessionView (zero CPU decode, zero JPEG recompression!).
    let app_clone = app.clone();
    tokio::spawn(async move {
        let Ok(mut video_recv) = conn.accept_uni().await else {
            let _ = app_clone.emit("session-closed", ());
            return;
        };

        let started = Instant::now();
        let mut frames = 0u64;
        let mut total_bytes = 0u64;
        let mut hdr = [0u8; 9];

        loop {
            if video_recv.read_exact(&mut hdr).await.is_err() {
                break;
            }
            let is_keyframe = (hdr[0] & 1) != 0;
            let width = u16::from_be_bytes([hdr[1], hdr[2]]) as u32;
            let height = u16::from_be_bytes([hdr[3], hdr[4]]) as u32;
            let frame_len = u32::from_be_bytes([hdr[5], hdr[6], hdr[7], hdr[8]]) as usize;
            if frame_len == 0 || frame_len > 8 * 1024 * 1024 {
                break;
            }
            let mut buf = vec![0u8; frame_len];
            if video_recv.read_exact(&mut buf).await.is_err() {
                break;
            }

            if hdr[0] == 0xA1 {
                let pcm_b64 = base64::engine::general_purpose::STANDARD.encode(&buf);
                let _ = app_clone.emit(
                    "session-audio",
                    AudioEventPayload {
                        sample_rate: width * 100,
                        channels: height.max(1),
                        pcm_b64,
                    },
                );
                continue;
            }

            frames += 1;
            total_bytes += frame_len as u64;
            let elapsed = started.elapsed().as_secs_f32().max(0.001);
            let fps = frames as f32 / elapsed;
            let rtt_ms = conn.rtt().as_secs_f32() * 1000.0;
            let bitrate_mbps = (total_bytes as f32 * 8.0) / (elapsed * 1_000_000.0);
            let nal_b64 = base64::engine::general_purpose::STANDARD.encode(&buf);

            let _ = app_clone.emit(
                "session-nal",
                NalPayload {
                    width,
                    height,
                    is_keyframe,
                    fps,
                    rtt_ms,
                    bitrate_mbps,
                    nal_b64,
                },
            );
        }
        let _ = app_clone.emit("session-closed", ());
    });

    Ok(())
}

#[tauri::command]
fn disconnect_session(state: State<'_, AppState>) {
    let mut guard = state.active_viewer.lock().expect("viewer lock");
    if let Some(active) = guard.take() {
        active.kvm_stop.store(true, Ordering::Relaxed);
        active.conn.close(0u32.into(), b"user_disconnect");
    }
}

#[tauri::command]
fn configure_kvm(
    state: State<'_, AppState>,
    enabled: bool,
    edge: String,
    locked: bool,
    resistance_ms: u32,
    speed_pct: u32,
) -> DeskLinkStatus {
    {
        let mut cfg = state.kvm_settings.lock().expect("kvm lock");
        cfg.enabled = enabled;
        cfg.edge = td_input::kvm::KvmEdge::from_str_name(&edge);
        cfg.locked = locked;
        cfg.resistance_ms = resistance_ms.min(1000);
        cfg.speed_pct = speed_pct.clamp(50, 200);
    }
    get_desk_link_status(state)
}

#[tauri::command]
fn get_desk_link_status(state: State<'_, AppState>) -> DeskLinkStatus {
    let cfg = state.kvm_settings.lock().expect("kvm lock").clone();
    let edge = match cfg.edge {
        td_input::kvm::KvmEdge::Left => "left",
        td_input::kvm::KvmEdge::Right => "right",
        td_input::kvm::KvmEdge::Top => "top",
        td_input::kvm::KvmEdge::Bottom => "bottom",
    }
    .to_string();
    let guard = state.active_viewer.lock().expect("viewer lock");
    if let Some(active) = guard.as_ref() {
        DeskLinkStatus {
            connected: active.conn.close_reason().is_none(),
            peer_ip: Some(active.peer_ip.clone()),
            peer_name: Some(active.peer_name.clone()),
            kvm_enabled: cfg.enabled,
            kvm_edge: edge,
            kvm_locked: cfg.locked,
            kvm_resistance_ms: cfg.resistance_ms,
            kvm_speed_pct: cfg.speed_pct,
        }
    } else {
        DeskLinkStatus {
            connected: false,
            peer_ip: None,
            peer_name: None,
            kvm_enabled: cfg.enabled,
            kvm_edge: edge,
            kvm_locked: cfg.locked,
            kvm_resistance_ms: cfg.resistance_ms,
            kvm_speed_pct: cfg.speed_pct,
        }
    }
}

#[tauri::command]
fn send_chat_message(state: State<'_, AppState>, text: String) {
    let sender = state.config.lock().expect("cfg lock").device_name.clone();
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.ctrl_tx.send(Envelope {
            msg: Some(Msg::Chat(ChatMessage {
                id: "1".into(),
                sender,
                text,
                ts_ms: 0,
            })),
        });
    }
}

#[tauri::command]
fn set_session_quality(state: State<'_, AppState>, preset: String) {
    let quality = match preset.as_str() {
        "speed" => 1,
        "best" | "quality" => 3,
        _ => 2,
    };
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.ctrl_tx.send(Envelope {
            msg: Some(Msg::SetQuality(SetQuality {
                quality,
                codec: 0,
                target_fps: 60,
                max_bitrate_kbps: 0,
                resolution_scale_pct: 100,
                yuv444: false,
            })),
        });
    }
}

#[tauri::command]
fn select_session_monitor(state: State<'_, AppState>, monitor_id: u32) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.ctrl_tx.send(Envelope {
            msg: Some(Msg::SelectMonitor(SelectMonitor {
                monitor_id,
                view_all: false,
            })),
        });
    }
}

#[tauri::command]
async fn remote_list_dir(
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<RemoteDirResponse, String> {
    let conn = state
        .active_viewer
        .lock()
        .expect("viewer lock")
        .as_ref()
        .map(|s| s.conn.clone())
        .ok_or_else(|| "Sin sesión remota activa".to_string())?;

    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    write_len_json(&mut send, &RemoteFileRequest::ListDir { path }).await?;
    let _ = send.finish();

    match read_len_json::<RemoteFileResponse>(&mut recv).await? {
        RemoteFileResponse::Dir { path, entries } => Ok(RemoteDirResponse { path, entries }),
        RemoteFileResponse::Error { message } => Err(message),
        _ => Err("Respuesta inesperada del host".into()),
    }
}

#[tauri::command]
async fn remote_download_file(
    state: State<'_, AppState>,
    remote_path: String,
    local_dir: String,
) -> Result<String, String> {
    let conn = state
        .active_viewer
        .lock()
        .expect("viewer lock")
        .as_ref()
        .map(|s| s.conn.clone())
        .ok_or_else(|| "Sin sesión remota activa".to_string())?;

    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    write_len_json(
        &mut send,
        &RemoteFileRequest::Download { path: remote_path },
    )
    .await?;
    let _ = send.finish();

    match read_len_json::<RemoteFileResponse>(&mut recv).await? {
        RemoteFileResponse::FileData {
            file_name,
            data_b64,
        } => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data_b64)
                .map_err(|e| e.to_string())?;
            let safe_name = Path::new(&file_name)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "download.bin".into());
            let dest = PathBuf::from(local_dir).join(safe_name);
            tokio::task::spawn_blocking(move || {
                std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
                Ok::<String, String>(dest.to_string_lossy().to_string())
            })
            .await
            .map_err(|e| e.to_string())?
        }
        RemoteFileResponse::Error { message } => Err(message),
        _ => Err("Respuesta inesperada del host".into()),
    }
}

#[tauri::command]
async fn remote_upload_file(
    state: State<'_, AppState>,
    local_path: String,
    remote_dir: String,
) -> Result<String, String> {
    let conn = state
        .active_viewer
        .lock()
        .expect("viewer lock")
        .as_ref()
        .map(|s| s.conn.clone())
        .ok_or_else(|| "Sin sesión remota activa".to_string())?;

    let (file_name, data_b64) = tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&local_path).map_err(|e| e.to_string())?;
        if meta.len() as usize > MAX_REMOTE_FILE_BYTES {
            return Err("El archivo supera el límite de 64 MB.".into());
        }
        let bytes = std::fs::read(&local_path).map_err(|e| e.to_string())?;
        let name = Path::new(&local_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "upload.bin".into());
        Ok::<(String, String), String>((
            name,
            base64::engine::general_purpose::STANDARD.encode(bytes),
        ))
    })
    .await
    .map_err(|e| e.to_string())??;

    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    write_len_json(
        &mut send,
        &RemoteFileRequest::Upload {
            remote_dir,
            file_name,
            data_b64,
        },
    )
    .await?;
    let _ = send.finish();

    match read_len_json::<RemoteFileResponse>(&mut recv).await? {
        RemoteFileResponse::Uploaded { saved_path } => Ok(saved_path),
        RemoteFileResponse::Error { message } => Err(message),
        _ => Err("Respuesta inesperada del host".into()),
    }
}

#[tauri::command]
async fn remote_exec_shell(
    state: State<'_, AppState>,
    command: String,
) -> Result<ShellOutputInfo, String> {
    let conn = state
        .active_viewer
        .lock()
        .expect("viewer lock")
        .as_ref()
        .map(|s| s.conn.clone())
        .ok_or_else(|| "Conecta primero con un equipo para usar la Terminal Remota.".to_string())?;

    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    write_len_json(&mut send, &RemoteFileRequest::ExecShell { command }).await?;
    let _ = send.finish();

    match read_len_json::<RemoteFileResponse>(&mut recv).await? {
        RemoteFileResponse::ShellOutput {
            stdout,
            stderr,
            exit_code,
        } => Ok(ShellOutputInfo {
            stdout,
            stderr,
            exit_code,
        }),
        RemoteFileResponse::Error { message } => Err(message),
        _ => Err("Respuesta inesperada del host".into()),
    }
}

#[tauri::command]
fn push_clipboard_text(state: State<'_, AppState>, text: String) -> Result<(), String> {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.ctrl_tx.send(Envelope {
            msg: Some(Msg::Clipboard(ClipboardMessage {
                content: Some(ClipContent::Text(text)),
            })),
        });
        Ok(())
    } else {
        Err("Sin sesión activa".into())
    }
}

#[tauri::command]
fn send_mouse_abs(state: State<'_, AppState>, x: f32, y: f32) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.input_tx.send(InputEvent {
            ts_us: 0,
            ev: Some(Ev::MouseAbs(MouseMoveAbs { monitor: 0, x, y })),
        });
    }
}

#[tauri::command]
fn send_mouse_button(state: State<'_, AppState>, button: i32, down: bool) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.input_tx.send(InputEvent {
            ts_us: 0,
            ev: Some(Ev::MouseButton(MouseButton { button, down })),
        });
    }
}

#[tauri::command]
fn send_mouse_wheel(state: State<'_, AppState>, dx: i32, dy: i32) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.input_tx.send(InputEvent {
            ts_us: 0,
            ev: Some(Ev::MouseWheel(MouseWheel { dx, dy })),
        });
    }
}

#[tauri::command]
fn send_key_event(state: State<'_, AppState>, usb_hid: u32, down: bool) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.input_tx.send(InputEvent {
            ts_us: 0,
            ev: Some(Ev::Key(Key {
                scancode: 0,
                extended: false,
                down,
                usb_hid,
            })),
        });
    }
}

#[tauri::command]
fn send_text_event(state: State<'_, AppState>, text: String) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.input_tx.send(InputEvent {
            ts_us: 0,
            ev: Some(Ev::Text(TextInput { text })),
        });
    }
}

#[tauri::command]
fn release_all_keys(state: State<'_, AppState>) {
    if let Some(active) = state.active_viewer.lock().expect("viewer lock").as_ref() {
        let _ = active.input_tx.send(InputEvent {
            ts_us: 0,
            ev: Some(Ev::ReleaseAll(ReleaseAll {})),
        });
    }
}

#[tauri::command]
async fn get_local_device(state: State<'_, AppState>) -> Result<LocalDeviceInfo, String> {
    let (device_name, port) = {
        let cfg = state.config.lock().expect("config lock");
        (cfg.device_name.clone(), cfg.network.port)
    };
    let ts = get_tailscale_cached(Arc::clone(&state.tailscale_cache)).await;
    let lan_ip = tokio::task::spawn_blocking(local_lan_ipv4)
        .await
        .ok()
        .flatten()
        .map(|ip| ip.to_string());

    Ok(LocalDeviceInfo {
        app_name: brand::APP_NAME.to_string(),
        version: brand::APP_VERSION.to_string(),
        device_id: state.identity.device_id(),
        formatted_id: state.identity.formatted_device_id(),
        device_name,
        fingerprint: state.identity.fingerprint(),
        port,
        tailscale_ip: ts.self_ip.map(|ip| ip.to_string()),
        lan_ip,
        tailscale_installed: ts.installed,
        tailscale_running: ts.running,
        tailnet_name: ts.tailnet_name,
    })
}

#[tauri::command]
async fn get_tailscale_summary(state: State<'_, AppState>) -> Result<TailscaleSummary, String> {
    Ok(get_tailscale_cached(Arc::clone(&state.tailscale_cache)).await)
}

#[tauri::command]
async fn list_discovered_peers(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeer>, String> {
    let ts = get_tailscale_cached(Arc::clone(&state.tailscale_cache)).await;

    let live_lan: Vec<LanBeacon> = {
        let mut map = state.lan_peers.lock().expect("lan peers lock");
        map.retain(|_, (seen, _)| seen.elapsed() < Duration::from_secs(15));
        map.values().map(|(_, b)| b.clone()).collect()
    };

    let mut out: Vec<DiscoveredPeer> = Vec::new();
    let mut seen_ts_ips: Vec<IpAddr> = Vec::new();
    let mut seen_names: Vec<String> = Vec::new();

    for b in live_lan {
        let lan_ip = b.lan_ip.as_deref().and_then(|s| s.parse::<IpAddr>().ok());
        let ts_ip = b
            .tailscale_ip
            .as_deref()
            .and_then(|s| s.parse::<IpAddr>().ok());
        if let Some(ip) = ts_ip {
            seen_ts_ips.push(ip);
        }
        seen_names.push(b.name.to_ascii_lowercase());
        let route = if lan_ip.is_some() {
            RouteKind::LanDirect
        } else {
            RouteKind::TailscaleDirect
        };
        out.push(DiscoveredPeer {
            id: b.device_id,
            name: b.name,
            dns_name: None,
            os: b.os,
            tailscale_ip: ts_ip,
            lan_ip,
            online: true,
            route,
            relay_region: None,
            rtt_ms: Some(if lan_ip.is_some() { 2 } else { 14 }),
            tailscale_user: ts.tailnet_name.clone(),
        });
    }

    for p in ts.peers {
        let os = p.os.to_ascii_lowercase();
        if !(os.contains("windows") || os.contains("mac") || os.contains("linux")) {
            continue;
        }
        let norm_name = p.name.to_ascii_lowercase();
        if let Some(existing) = out.iter_mut().find(|e| {
            (p.tailscale_ip.is_some() && e.tailscale_ip == p.tailscale_ip)
                || e.name.to_ascii_lowercase() == norm_name
        }) {
            if existing.tailscale_ip.is_none() {
                existing.tailscale_ip = p.tailscale_ip;
            }
            continue;
        }
        if let Some(ts_ip) = p.tailscale_ip {
            if seen_ts_ips.contains(&ts_ip) {
                continue;
            }
        }
        if seen_names.contains(&norm_name) {
            continue;
        }
        out.push(p);
    }

    Ok(out)
}

/// Resolve a 6-digit pairing code to a reachable peer across BOTH LAN and Tailscale.
#[tauri::command]
async fn resolve_pairing_code(
    state: State<'_, AppState>,
    code: String,
) -> Result<DiscoveredPeer, String> {
    let clean: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    if clean.len() != 6 {
        return Err("Introduce un código de 6 dígitos (ej. 482 917).".into());
    }
    let hint = pairing_code_hint(&clean);

    // 1. Instant lookup in live LAN + Tailscale beacons by cryptographic code_hint
    {
        let mut map = state.lan_peers.lock().expect("lan peers lock");
        map.retain(|_, (seen, _)| seen.elapsed() < Duration::from_secs(15));
        if let Some((_, b)) = map
            .values()
            .find(|(_, b)| b.code_hint.as_deref() == Some(hint.as_str()))
        {
            let lan_ip = b.lan_ip.as_deref().and_then(|s| s.parse::<IpAddr>().ok());
            let ts_ip = b
                .tailscale_ip
                .as_deref()
                .and_then(|s| s.parse::<IpAddr>().ok());
            return Ok(DiscoveredPeer {
                id: b.device_id.clone(),
                name: b.name.clone(),
                dns_name: None,
                os: b.os.clone(),
                tailscale_ip: ts_ip,
                lan_ip,
                online: true,
                route: if lan_ip.is_some() {
                    RouteKind::LanDirect
                } else {
                    RouteKind::TailscaleDirect
                },
                relay_region: None,
                rtt_ms: Some(if lan_ip.is_some() { 2 } else { 14 }),
                tailscale_user: None,
            });
        }
    }

    // 2. Fallback: probe online Tailscale peers & paired devices in parallel with the 6-digit code
    let ts = get_tailscale_cached(Arc::clone(&state.tailscale_cache)).await;
    let port = state.config.lock().expect("config lock").network.port;
    let mut candidates: Vec<DiscoveredPeer> = ts
        .peers
        .into_iter()
        .filter(|p| p.online && (p.lan_ip.is_some() || p.tailscale_ip.is_some()))
        .collect();
    {
        let paired = state.paired_devices.lock().expect("paired lock");
        for dev in paired.iter() {
            if let Ok(ip) = dev.ip.parse::<IpAddr>() {
                let already = candidates
                    .iter()
                    .any(|c| c.lan_ip == Some(ip) || c.tailscale_ip == Some(ip));
                if !already {
                    candidates.push(DiscoveredPeer {
                        id: dev.id.clone(),
                        name: dev.name.clone(),
                        dns_name: None,
                        os: dev.os.clone(),
                        tailscale_ip: if is_tailscale_ip(ip) { Some(ip) } else { None },
                        lan_ip: if is_private_lan_ip(ip) && !is_tailscale_ip(ip) {
                            Some(ip)
                        } else {
                            None
                        },
                        online: true,
                        route: if is_tailscale_ip(ip) {
                            RouteKind::TailscaleDirect
                        } else {
                            RouteKind::LanDirect
                        },
                        relay_region: None,
                        rtt_ms: Some(10),
                        tailscale_user: None,
                    });
                }
            }
        }
    }

    let mut set = tokio::task::JoinSet::new();
    for peer in candidates {
        let code_try = clean.clone();
        set.spawn(async move {
            let mut ips = Vec::new();
            if let Some(ip) = peer.lan_ip {
                ips.push(ip);
            }
            if let Some(ip) = peer.tailscale_ip {
                ips.push(ip);
            }
            let (conn, _) = connect_quic_happy_eyeballs(ips, port).await.ok()?;
            let (mut send, mut recv) = conn.open_bi().await.ok()?;
            send_proto(
                &mut send,
                &Envelope {
                    msg: Some(Msg::AuthRequest(AuthRequest {
                        method: AuthMethod::AuthPake as i32,
                        spake2_msg: code_try.into_bytes(),
                        session_token: Vec::new(),
                        requested_permissions: None,
                    })),
                },
            )
            .await
            .ok()?;
            let env =
                tokio::time::timeout(Duration::from_secs(3), recv_proto::<Envelope>(&mut recv))
                    .await
                    .ok()?
                    .ok()?;
            conn.close(0u32.into(), b"code_probe");
            match env.msg {
                Some(Msg::AuthResult(res)) if res.ok => Some(peer),
                _ => None,
            }
        });
    }

    while let Some(res) = set.join_next().await {
        if let Ok(Some(found)) = res {
            set.abort_all();
            return Ok(found);
        }
    }

    Err("No se encontró ningún equipo en LAN ni en Tailscale con ese código. Asegúrate de que TailDesk está abierto en el otro equipo.".into())
}

#[tauri::command]
fn list_local_monitors() -> Vec<LocalMonitorInfo> {
    if let Ok(cap) = td_capture::create_default_capturer() {
        if let Ok(list) = cap.monitors() {
            if !list.is_empty() {
                return list
                    .into_iter()
                    .map(|m| LocalMonitorInfo {
                        id: m.id,
                        name: m.name,
                        width: m.width,
                        height: m.height,
                        primary: m.primary,
                    })
                    .collect();
            }
        }
    }
    vec![LocalMonitorInfo {
        id: 0,
        name: "Pantalla principal".into(),
        width: 1920,
        height: 1080,
        primary: true,
    }]
}

#[tauri::command]
fn get_screen_share_state(state: State<'_, AppState>) -> ScreenShareState {
    state.screen_share.lock().expect("share lock").clone()
}

#[tauri::command]
fn set_screen_share_state(
    state: State<'_, AppState>,
    active: bool,
    monitor_id: u32,
    share_audio: bool,
    view_only: bool,
) -> ScreenShareState {
    let next = ScreenShareState {
        active,
        monitor_id,
        share_audio,
        view_only,
    };
    *state.screen_share.lock().expect("share lock") = next.clone();
    {
        let mut cfg = state.config.lock().expect("config lock");
        cfg.video.target_fps = 60;
        cfg.audio.enabled_by_default = share_audio;
    }
    next
}

#[tauri::command]
fn get_pairing_code(state: State<'_, AppState>) -> String {
    state.pairing_code.lock().expect("code lock").clone()
}

#[tauri::command]
fn rotate_pairing_code(state: State<'_, AppState>) -> String {
    let next = generate_6_digit_code();
    *state.pairing_code.lock().expect("code lock") = next.clone();
    next
}

#[tauri::command]
fn list_paired_devices(state: State<'_, AppState>) -> Vec<PairedDevice> {
    state.paired_devices.lock().expect("paired lock").clone()
}

#[tauri::command]
async fn pair_device(
    state: State<'_, AppState>,
    ip: String,
    alt_ips: Option<Vec<String>>,
    port: u16,
    code: String,
    name: String,
    os: String,
) -> Result<PairedDevice, String> {
    let candidates = collect_candidate_ips(&state, &ip, alt_ips);
    let (conn, connected_ip) = connect_quic_happy_eyeballs(candidates, port).await?;
    let effective_ip = connected_ip.to_string();

    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    send_proto(
        &mut send,
        &Envelope {
            msg: Some(Msg::AuthRequest(AuthRequest {
                method: AuthMethod::AuthPake as i32,
                spake2_msg: code.replace(' ', "").into_bytes(),
                session_token: Vec::new(),
                requested_permissions: None,
            })),
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    let env = tokio::time::timeout(Duration::from_secs(5), recv_proto::<Envelope>(&mut recv))
        .await
        .map_err(|_| "Tiempo de espera agotado verificando código.".to_string())?
        .map_err(|e| e.to_string())?;
    conn.close(0u32.into(), b"paired");

    match env.msg {
        Some(Msg::AuthResult(res)) if res.ok => {}
        Some(Msg::AuthResult(res)) => {
            return Err(if res.reason.is_empty() {
                "Código de emparejamiento incorrecto.".into()
            } else {
                res.reason
            });
        }
        _ => return Err("Respuesta inesperada del equipo remoto.".into()),
    }

    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let dev = PairedDevice {
        id: effective_ip.clone(),
        name: if name.trim().is_empty() {
            effective_ip.clone()
        } else {
            name.trim().to_string()
        },
        os,
        ip: effective_ip,
        port,
        paired_at_unix: now_unix,
        modules: DeviceModules::default(),
    };

    let mut list = state.paired_devices.lock().expect("paired lock");
    list.retain(|d| d.ip != dev.ip);
    list.insert(0, dev.clone());
    let json = serde_json::to_string_pretty(&*list).map_err(|e| e.to_string())?;
    std::fs::write(state.paired_devices_path(), json).map_err(|e| e.to_string())?;
    Ok(dev)
}

#[tauri::command]
fn update_paired_modules(
    state: State<'_, AppState>,
    id: String,
    modules: DeviceModules,
) -> Result<Vec<PairedDevice>, String> {
    let mut list = state.paired_devices.lock().expect("paired lock");
    if let Some(dev) = list.iter_mut().find(|d| d.id == id || d.ip == id) {
        dev.modules = modules;
    }
    let json = serde_json::to_string_pretty(&*list).map_err(|e| e.to_string())?;
    std::fs::write(state.paired_devices_path(), json).map_err(|e| e.to_string())?;
    Ok(list.clone())
}

#[tauri::command]
fn unpair_device(state: State<'_, AppState>, id: String) -> Result<Vec<PairedDevice>, String> {
    let mut list = state.paired_devices.lock().expect("paired lock");
    list.retain(|d| d.id != id && d.ip != id);
    let json = serde_json::to_string_pretty(&*list).map_err(|e| e.to_string())?;
    std::fs::write(state.paired_devices_path(), json).map_err(|e| e.to_string())?;
    Ok(list.clone())
}

#[tauri::command]
fn restart_app(app: AppHandle) {
    app.restart();
}

#[tauri::command]
fn list_recent_peers(state: State<'_, AppState>) -> Vec<RecentPeerRecord> {
    let mut recents = state.recent_peers.lock().expect("recent lock");
    let before = recents.len();
    recents.retain(|r| r.ip.trim().parse::<IpAddr>().is_ok());
    if recents.len() != before {
        if let Ok(json) = serde_json::to_string_pretty(&*recents) {
            let _ = std::fs::write(state.recent_peers_path(), json);
        }
    }
    recents.clone()
}

#[tauri::command]
fn remove_recent_peer(
    state: State<'_, AppState>,
    ip: String,
) -> Result<Vec<RecentPeerRecord>, String> {
    let mut recents = state.recent_peers.lock().expect("recent lock");
    recents.retain(|r| r.ip != ip);
    let json = serde_json::to_string_pretty(&*recents).map_err(|e| e.to_string())?;
    std::fs::write(state.recent_peers_path(), json).map_err(|e| e.to_string())?;
    Ok(recents.clone())
}

#[tauri::command]
fn record_recent_peer(
    state: State<'_, AppState>,
    record: RecentPeerRecord,
) -> Result<Vec<RecentPeerRecord>, String> {
    let mut recents = state.recent_peers.lock().expect("recent lock");
    recents.retain(|r| r.id != record.id && r.ip != record.ip);
    recents.insert(0, record);
    recents.truncate(30);
    let json = serde_json::to_string_pretty(&*recents).map_err(|e| e.to_string())?;
    std::fs::write(state.recent_peers_path(), json).map_err(|e| e.to_string())?;
    Ok(recents.clone())
}

#[tauri::command]
async fn test_signal_server(host: String, port: u16, insecure_dev: bool) -> Result<String, String> {
    let trimmed = host.trim().to_string();
    if trimmed.is_empty() {
        return Err("Introduce primero el dominio o IP del servidor.".into());
    }
    let addr = format!("{trimmed}:{port}");
    let t0 = Instant::now();
    tokio::time::timeout(
        Duration::from_secs(4),
        tokio::net::TcpStream::connect(&addr),
    )
    .await
    .map_err(|_| format!("Tiempo de espera agotado conectando a {addr}"))?
    .map_err(|e| format!("No se pudo conectar a {addr}: {e}"))?;
    let ms = t0.elapsed().as_millis();
    let proto = if insecure_dev { "ws" } else { "wss" };
    Ok(format!("Conexión OK ({proto}://{addr}) en {ms} ms"))
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.lock().expect("config lock").clone()
}

#[tauri::command]
fn save_config(state: State<'_, AppState>, config: AppConfig) -> Result<(), String> {
    config
        .save(&state.paths.config_file())
        .map_err(|e| e.to_string())?;
    *state.config.lock().expect("config lock") = config;
    Ok(())
}

#[tauri::command]
fn list_address_book(state: State<'_, AppState>) -> Vec<AddressBookEntry> {
    state.address_book.lock().expect("ab lock").clone()
}

#[tauri::command]
fn upsert_address_book_entry(
    state: State<'_, AppState>,
    entry: AddressBookEntry,
) -> Result<Vec<AddressBookEntry>, String> {
    let mut book = state.address_book.lock().expect("ab lock");
    if let Some(existing) = book.iter_mut().find(|e| e.id == entry.id) {
        *existing = entry;
    } else {
        book.push(entry);
    }
    let json = serde_json::to_string_pretty(&*book).map_err(|e| e.to_string())?;
    std::fs::write(state.address_book_path(), json).map_err(|e| e.to_string())?;
    Ok(book.clone())
}

#[tauri::command]
fn delete_address_book_entry(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<AddressBookEntry>, String> {
    let mut book = state.address_book.lock().expect("ab lock");
    book.retain(|e| e.id != id);
    let json = serde_json::to_string_pretty(&*book).map_err(|e| e.to_string())?;
    std::fs::write(state.address_book_path(), json).map_err(|e| e.to_string())?;
    Ok(book.clone())
}

#[tauri::command]
fn list_codecs() -> Vec<DetectedEncoder> {
    detect_available_encoders().to_vec()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = AppState::load_or_init();
    let host_id = state.identity.clone();
    let own_dev_id = state.identity.device_id();
    let host_cfg = Arc::clone(&state.config);
    let host_code = Arc::clone(&state.pairing_code);
    let host_share = Arc::clone(&state.screen_share);
    let lan_code = Arc::clone(&state.pairing_code);
    let lan_cfg = Arc::clone(&state.config);
    let lan_ts = Arc::clone(&state.tailscale_cache);
    let lan_peers = Arc::clone(&state.lan_peers);
    let host_port = state.config.lock().expect("config lock").network.port;

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            spawn_embedded_host(
                app.handle().clone(),
                host_id,
                host_cfg,
                host_code,
                host_share,
                host_port,
            );
            spawn_lan_discovery(own_dev_id, lan_cfg, lan_code, lan_ts, lan_peers);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            connect_session,
            disconnect_session,
            resolve_pairing_code,
            list_local_monitors,
            get_screen_share_state,
            set_screen_share_state,
            configure_kvm,
            get_desk_link_status,
            send_chat_message,
            set_session_quality,
            select_session_monitor,
            remote_list_dir,
            remote_download_file,
            remote_upload_file,
            remote_exec_shell,
            push_clipboard_text,
            get_pairing_code,
            rotate_pairing_code,
            list_paired_devices,
            pair_device,
            update_paired_modules,
            unpair_device,
            send_mouse_abs,
            send_mouse_button,
            send_mouse_wheel,
            send_key_event,
            send_text_event,
            release_all_keys,
            get_system_permissions,
            open_permission_settings,
            restart_app,
            get_default_dir,
            list_local_dir,
            set_unattended_password,
            disable_unattended_password,
            get_local_device,
            get_tailscale_summary,
            list_discovered_peers,
            list_recent_peers,
            record_recent_peer,
            remove_recent_peer,
            get_config,
            save_config,
            test_signal_server,
            list_address_book,
            upsert_address_book_entry,
            delete_address_book_entry,
            list_codecs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TailDesk desktop application");
}
