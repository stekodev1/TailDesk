//! Peer discovery over Tailscale LocalAPI and LAN mDNS + happy-eyeballs route selection (Task 5.3 & 8.4).

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::process::Command;

use serde::{Deserialize, Serialize};
use td_common::brand::DEFAULT_PORT;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("Tailscale CLI/LocalAPI unavailable: {0}")]
    TailscaleUnavailable(String),

    #[error("Failed to parse Tailscale status JSON: {0}")]
    Parse(#[from] serde_json::Error),
}

pub type DiscoveryResult<T> = Result<T, DiscoveryError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    LanDirect,
    TailscaleDirect,
    TailscaleDerp,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub id: String,
    pub name: String,
    pub dns_name: Option<String>,
    pub os: String,
    pub tailscale_ip: Option<IpAddr>,
    pub lan_ip: Option<IpAddr>,
    pub online: bool,
    pub route: RouteKind,
    pub relay_region: Option<String>,
    pub rtt_ms: Option<u32>,
    pub tailscale_user: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailscaleSummary {
    pub installed: bool,
    pub running: bool,
    pub self_ip: Option<IpAddr>,
    pub tailnet_name: Option<String>,
    pub peers: Vec<DiscoveredPeer>,
}

/// Check whether an IP address belongs to Tailscale CGNAT (`100.64.0.0/10`) or ULA (`fd7a:115c:a1e0::/48`).
pub fn is_tailscale_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 100 && (64..=127).contains(&b)
        }
        IpAddr::V6(v6) => {
            let segs = v6.segments();
            segs[0] == 0xfd7a && segs[1] == 0x115c && segs[2] == 0xa1e0
        }
    }
}

/// Check whether an IP address is a private LAN or loopback address (never public Internet).
pub fn is_private_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Check whether a bind/source IP is permitted under TailDesk's restricted listen policy (Task 9.3).
pub fn is_allowed_listen_ip(ip: IpAddr, scope: td_common::config::ListenScope) -> bool {
    use td_common::config::ListenScope;
    match scope {
        ListenScope::TailscaleOnly => is_tailscale_ip(ip) || ip.is_loopback(),
        ListenScope::LanOnly => (is_private_lan_ip(ip) && !is_tailscale_ip(ip)) || ip.is_loopback(),
        ListenScope::Both => is_tailscale_ip(ip) || is_private_lan_ip(ip),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandidateRoute {
    pub addr: SocketAddr,
    pub kind: RouteKind,
    pub rtt_ms: u32,
}

/// Happy-eyeballs route selector (Section 12.2):
/// If both LAN direct and Tailscale are reachable and `prefer_lan` is true, prefer LAN direct;
/// otherwise choose the lowest-RTT direct route before falling back to DERP relay.
pub fn select_best_route(
    candidates: &[CandidateRoute],
    prefer_lan: bool,
) -> Option<CandidateRoute> {
    if candidates.is_empty() {
        return None;
    }
    if prefer_lan {
        if let Some(best_lan) = candidates
            .iter()
            .filter(|c| c.kind == RouteKind::LanDirect)
            .min_by_key(|c| c.rtt_ms)
        {
            return Some(*best_lan);
        }
    }
    if let Some(best_direct) = candidates
        .iter()
        .filter(|c| matches!(c.kind, RouteKind::LanDirect | RouteKind::TailscaleDirect))
        .min_by_key(|c| c.rtt_ms)
    {
        return Some(*best_direct);
    }
    candidates.iter().min_by_key(|c| c.rtt_ms).copied()
}

#[derive(Debug, Deserialize)]
struct TsStatusJson {
    #[serde(rename = "BackendState", default)]
    backend_state: String,
    #[serde(rename = "CurrentTailnet")]
    current_tailnet: Option<TsTailnet>,
    #[serde(rename = "Self")]
    self_node: Option<TsNode>,
    #[serde(rename = "Peer", default)]
    peer: BTreeMap<String, TsNode>,
}

#[derive(Debug, Deserialize)]
struct TsTailnet {
    #[serde(rename = "Name", default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct TsNode {
    #[serde(rename = "HostName", default)]
    host_name: String,
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "OS", default)]
    os: String,
    #[serde(rename = "TailscaleIPs", default)]
    tailscale_ips: Vec<String>,
    #[serde(rename = "Online", default)]
    online: bool,
    #[serde(rename = "CurAddr", default)]
    cur_addr: String,
    #[serde(rename = "Relay", default)]
    relay: String,
}

/// Parse `tailscale status --json` or LocalAPI `/localapi/v0/status` JSON into `TailscaleSummary`.
pub fn parse_tailscale_status_json(json_str: &str) -> DiscoveryResult<TailscaleSummary> {
    let raw: TsStatusJson = serde_json::from_str(json_str)?;
    let running = raw.backend_state.eq_ignore_ascii_case("Running");
    let self_ip = raw.self_node.as_ref().and_then(|n| {
        n.tailscale_ips
            .iter()
            .find_map(|s| s.parse::<IpAddr>().ok())
    });
    let tailnet_name = raw
        .current_tailnet
        .map(|t| t.name)
        .filter(|s| !s.is_empty());

    let mut peers = Vec::with_capacity(raw.peer.len());
    for (key, node) in raw.peer {
        let ts_ip = node
            .tailscale_ips
            .iter()
            .find_map(|s| s.parse::<IpAddr>().ok());
        let (route, relay_region) = if !node.online {
            (RouteKind::Offline, None)
        } else if !node.cur_addr.is_empty() {
            (RouteKind::TailscaleDirect, None)
        } else if !node.relay.is_empty() {
            (RouteKind::TailscaleDerp, Some(node.relay.clone()))
        } else {
            (RouteKind::TailscaleDirect, None)
        };

        let clean_dns = node.dns_name.trim_end_matches('.').to_string();
        peers.push(DiscoveredPeer {
            id: key,
            name: if node.host_name.is_empty() {
                clean_dns.clone()
            } else {
                node.host_name
            },
            dns_name: if clean_dns.is_empty() {
                None
            } else {
                Some(clean_dns)
            },
            os: node.os,
            tailscale_ip: ts_ip,
            lan_ip: None,
            online: node.online,
            route,
            relay_region,
            rtt_ms: None,
            tailscale_user: tailnet_name.clone(),
        });
    }

    Ok(TailscaleSummary {
        installed: true,
        running,
        self_ip,
        tailnet_name,
        peers,
    })
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Query local Tailscale status via CLI (`tailscale` in PATH or standard Windows/macOS install paths).
pub fn query_tailscale_status() -> TailscaleSummary {
    let candidates: &[&str] = if cfg!(windows) {
        &[
            "tailscale",
            r"C:\Program Files\Tailscale\tailscale.exe",
            r"C:\Program Files (x86)\Tailscale\tailscale.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "tailscale",
            "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
            "/usr/local/bin/tailscale",
            "/opt/homebrew/bin/tailscale",
        ]
    } else {
        &["tailscale", "/usr/bin/tailscale"]
    };

    let mut saw_installed = false;
    for bin in candidates {
        let mut cmd = Command::new(bin);
        cmd.args(["status", "--json"]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Ok(summary) = parse_tailscale_status_json(&text) {
                    return summary;
                }
                saw_installed = true;
            }
            Ok(_) => {
                saw_installed = true;
                continue;
            }
            Err(_) => continue,
        }
    }

    // Fallback on macOS/Linux: detect active Tailscale 100.64.0.0/10 IP via `ifconfig`
    // (covers Mac App Store sandboxed Tailscale where CLI access may be restricted).
    #[cfg(unix)]
    if let Some(ts_ip) = detect_tailscale_ip_from_ifconfig() {
        return TailscaleSummary {
            installed: true,
            running: true,
            self_ip: Some(ts_ip),
            tailnet_name: Some("tailnet".into()),
            peers: Vec::new(),
        };
    }

    TailscaleSummary {
        installed: saw_installed,
        running: false,
        self_ip: None,
        tailnet_name: None,
        peers: Vec::new(),
    }
}

#[cfg(unix)]
fn detect_tailscale_ip_from_ifconfig() -> Option<IpAddr> {
    let out = Command::new("/sbin/ifconfig").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for tok in text.split_whitespace() {
        if let Ok(v4) = tok.parse::<std::net::Ipv4Addr>() {
            let ip = IpAddr::V4(v4);
            if is_tailscale_ip(ip) {
                return Some(ip);
            }
        }
    }
    None
}

/// Detect the primary local private LAN IPv4 address without sending any network packets.
pub fn local_lan_ipv4() -> Option<IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    if is_private_lan_ip(ip) && !is_tailscale_ip(ip) {
        Some(ip)
    } else {
        None
    }
}

/// Discover active private LAN hosts from the local ARP neighbor table (works on Windows/macOS/Linux without admin).
pub fn discover_lan_peers() -> Vec<DiscoveredPeer> {
    let self_ip = local_lan_ipv4();
    let output = match Command::new("arp").arg("-a").output() {
        Ok(o) if o.status.success() => o,
        _ => return Vec::new(),
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut seen = std::collections::BTreeSet::new();
    let mut peers = Vec::new();

    for line in text.lines() {
        // Ignore multicast / broadcast / static non-unicast lines
        let lower = line.to_ascii_lowercase();
        if lower.contains("ff-ff-ff") || lower.contains("ff:ff:ff") {
            continue;
        }
        // Extract first valid private IPv4 token on the line
        let found_ip = line.split_whitespace().find_map(|tok| {
            let clean = tok.trim_matches(|c| c == '(' || c == ')' || c == ',');
            clean.parse::<std::net::Ipv4Addr>().ok()
        });
        let Some(v4) = found_ip else { continue };
        let ip = IpAddr::V4(v4);
        let octets = v4.octets();
        // Skip broadcast (.255), network (.0), multicast, loopback, and self
        if octets[3] == 0 || octets[3] == 255 || !v4.is_private() || Some(ip) == self_ip {
            continue;
        }
        if !seen.insert(v4) {
            continue;
        }

        // Try extracting hostname from macOS/Linux `arp -a` (`hostname (192.168.1.x)`)
        let parsed_name = line
            .split_whitespace()
            .next()
            .filter(|first| {
                !first.contains('.')
                    && *first != "?"
                    && first.parse::<std::net::Ipv4Addr>().is_err()
            })
            .map(ToString::to_string);

        let name = parsed_name.unwrap_or_else(|| format!("LAN-{}", v4));
        peers.push(DiscoveredPeer {
            id: format!("lan-{v4}"),
            name,
            dns_name: None,
            os: "lan".into(),
            tailscale_ip: None,
            lan_ip: Some(ip),
            online: true,
            route: RouteKind::LanDirect,
            relay_region: None,
            rtt_ms: Some(2),
            tailscale_user: None,
        });
    }

    peers
}

/// Build an mDNS TXT record map for `_taildesk._udp.local.` announcements (Section 12.1).
pub fn build_mdns_txt_records(
    device_id: &str,
    device_name: &str,
    version: &str,
) -> Vec<(String, String)> {
    vec![
        ("id".into(), device_id.into()),
        ("name".into(), device_name.into()),
        ("v".into(), version.into()),
        ("port".into(), DEFAULT_PORT.to_string()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;
    use td_common::config::ListenScope;

    #[test]
    fn parse_mock_tailscale_localapi_detects_direct_derp_and_offline() {
        let mock_json = r#"{
          "BackendState": "Running",
          "CurrentTailnet": { "Name": "demo@tailnet" },
          "Self": { "HostName": "Workstation-1", "TailscaleIPs": ["100.84.12.7"], "Online": true },
          "Peer": {
            "node-1": {
              "HostName": "PC-Casa",
              "DNSName": "pc-casa.tailnet.ts.net.",
              "OS": "windows",
              "TailscaleIPs": ["100.84.12.10"],
              "Online": true,
              "CurAddr": "192.168.1.40:41641",
              "Relay": "mad"
            },
            "node-2": {
              "HostName": "Oficina",
              "DNSName": "oficina.tailnet.ts.net.",
              "OS": "linux",
              "TailscaleIPs": ["100.84.12.22"],
              "Online": true,
              "CurAddr": "",
              "Relay": "mad"
            },
            "node-3": {
              "HostName": "Portatil",
              "DNSName": "portatil.tailnet.ts.net.",
              "OS": "macos",
              "TailscaleIPs": ["100.84.12.33"],
              "Online": false
            }
          }
        }"#;

        let summary = parse_tailscale_status_json(mock_json).expect("parse");
        assert!(summary.running);
        assert_eq!(summary.tailnet_name.as_deref(), Some("demo@tailnet"));
        assert_eq!(summary.peers.len(), 3);

        let casa = summary.peers.iter().find(|p| p.name == "PC-Casa").unwrap();
        assert_eq!(casa.route, RouteKind::TailscaleDirect);
        let oficina = summary.peers.iter().find(|p| p.name == "Oficina").unwrap();
        assert_eq!(oficina.route, RouteKind::TailscaleDerp);
        assert_eq!(oficina.relay_region.as_deref(), Some("mad"));
        let portatil = summary.peers.iter().find(|p| p.name == "Portatil").unwrap();
        assert_eq!(portatil.route, RouteKind::Offline);
    }

    #[test]
    fn happy_eyeballs_prefers_lan_over_tailscale_and_direct_over_derp() {
        let lan = CandidateRoute {
            addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 40)), 47800),
            kind: RouteKind::LanDirect,
            rtt_ms: 2,
        };
        let ts = CandidateRoute {
            addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(100, 84, 12, 10)), 47800),
            kind: RouteKind::TailscaleDirect,
            rtt_ms: 14,
        };
        let derp = CandidateRoute {
            addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(100, 84, 12, 10)), 47800),
            kind: RouteKind::TailscaleDerp,
            rtt_ms: 48,
        };

        assert_eq!(select_best_route(&[derp, ts, lan], true), Some(lan));
        assert_eq!(select_best_route(&[derp, ts], true), Some(ts));
        assert_eq!(select_best_route(&[derp], true), Some(derp));
    }

    #[test]
    fn listen_scope_blocks_public_ips() {
        let public_ip = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
        let lan_ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50));
        let ts_ip = IpAddr::V4(Ipv4Addr::new(100, 84, 12, 7));

        assert!(!is_allowed_listen_ip(public_ip, ListenScope::Both));
        assert!(is_allowed_listen_ip(lan_ip, ListenScope::Both));
        assert!(is_allowed_listen_ip(ts_ip, ListenScope::Both));
        assert!(!is_allowed_listen_ip(lan_ip, ListenScope::TailscaleOnly));
        assert!(is_allowed_listen_ip(ts_ip, ListenScope::TailscaleOnly));
        assert!(!is_allowed_listen_ip(ts_ip, ListenScope::LanOnly));
        assert!(is_allowed_listen_ip(lan_ip, ListenScope::LanOnly));
    }
}
