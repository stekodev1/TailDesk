export type RouteKind = "lan_direct" | "tailscale_direct" | "tailscale_derp" | "offline";

export interface LocalDeviceInfo {
  app_name: string;
  version: string;
  device_id: string;
  formatted_id: string;
  device_name: string;
  fingerprint: string;
  port: number;
  tailscale_ip: string | null;
  lan_ip: string | null;
  tailscale_installed?: boolean;
  tailscale_running?: boolean;
  tailnet_name?: string | null;
}

export interface PeerDevice {
  id: string;
  formatted_id: string;
  name: string;
  os: "windows" | "linux" | "macos" | "android";
  route: RouteKind;
  rtt_ms: number | null;
  ip: string;
  lan_ip?: string | null;
  tailscale_ip?: string | null;
  initial_password?: string;
  favorite?: boolean;
  recent?: boolean;
  tags?: string[];
  fingerprint: string;
  tailscale_user?: string;
}

interface RawDiscoveredPeer {
  id: string;
  name: string;
  dns_name: string | null;
  os: string;
  tailscale_ip: string | null;
  lan_ip: string | null;
  online: boolean;
  route: RouteKind;
  relay_region: string | null;
  rtt_ms: number | null;
  tailscale_user: string | null;
}

interface RecentPeerRecord {
  id: string;
  name: string;
  ip: string;
  os: string;
  route: string;
  last_connected_unix: number;
}

export const DEMO_LOCAL_DEVICE: LocalDeviceInfo = {
  app_name: "TailDesk",
  version: "0.1.0",
  device_id: "482913077",
  formatted_id: "482 913 077",
  device_name: "TailDesk-Workstation",
  fingerprint: "7F3A-91C2-0B44-E6D1",
  port: 47800,
  tailscale_ip: "100.84.12.7",
  lan_ip: "192.168.1.40",
  tailscale_installed: true,
  tailscale_running: true,
  tailnet_name: "demo@tailnet",
};

export const DEMO_PEERS: PeerDevice[] = [
  {
    id: "391004221",
    formatted_id: "391 004 221",
    name: "Studio-PC",
    os: "windows",
    route: "tailscale_direct",
    rtt_ms: 14,
    ip: "100.84.12.10",
    favorite: true,
    recent: true,
    tags: ["Casa", "GPU"],
    fingerprint: "A19C-44D0-82EF-19B3",
    tailscale_user: "demo@tailnet",
  },
];

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function normalizeOs(raw: string): PeerDevice["os"] {
  const l = raw.toLowerCase();
  if (l.includes("mac") || l.includes("darwin") || l.includes("ios")) return "macos";
  if (l.includes("linux")) return "linux";
  if (l.includes("android")) return "android";
  return "windows";
}

export async function fetchLocalDevice(): Promise<LocalDeviceInfo> {
  if (!isTauriRuntime()) return DEMO_LOCAL_DEVICE;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<LocalDeviceInfo>("get_local_device");
}

export async function fetchRealPeers(): Promise<PeerDevice[]> {
  if (!isTauriRuntime()) return DEMO_PEERS;
  const { invoke } = await import("@tauri-apps/api/core");
  const [discovered, recents] = await Promise.all([
    invoke<RawDiscoveredPeer[]>("list_discovered_peers"),
    invoke<RecentPeerRecord[]>("list_recent_peers"),
  ]);

  const recentIps = new Set(recents.map((r) => r.ip));
  const map = new Map<string, PeerDevice>();
  const seenNames = new Set<string>();
  const seenIds = new Set<string>();

  for (const p of discovered) {
    const ip = p.lan_ip ?? p.tailscale_ip ?? "";
    if (!ip) continue;
    const normName = p.name.trim().toLowerCase();
    seenNames.add(normName);
    seenIds.add(p.id);
    map.set(ip, {
      id: p.id,
      formatted_id: ip,
      name: p.name,
      os: normalizeOs(p.os),
      route: p.route,
      rtt_ms: p.rtt_ms,
      ip,
      lan_ip: p.lan_ip,
      tailscale_ip: p.tailscale_ip,
      recent: recentIps.has(ip) || (p.tailscale_ip ? recentIps.has(p.tailscale_ip) : false),
      fingerprint: "TOFU",
      tailscale_user: p.tailscale_user ?? undefined,
    });
  }

  for (const r of recents) {
    const normName = r.name.trim().toLowerCase();
    // Never show a stale recent entry (e.g. old Tailscale IP) if that device is already live
    if (!map.has(r.ip) && !seenIds.has(r.id) && !seenNames.has(normName)) {
      map.set(r.ip, {
        id: r.id,
        formatted_id: r.ip,
        name: r.name,
        os: normalizeOs(r.os),
        route: "offline",
        rtt_ms: null,
        ip: r.ip,
        recent: true,
        fingerprint: "TOFU",
      });
    }
  }

  return Array.from(map.values());
}

export async function resolvePairingCode(code: string): Promise<PeerDevice> {
  const clean = code.replace(/\D+/g, "");
  if (!isTauriRuntime()) {
    return { ...DEMO_PEERS[0], initial_password: clean };
  }
  const { invoke } = await import("@tauri-apps/api/core");
  const p = await invoke<RawDiscoveredPeer>("resolve_pairing_code", { code: clean });
  const ip = p.lan_ip ?? p.tailscale_ip ?? "";
  return {
    id: p.id,
    formatted_id: ip,
    name: p.name,
    os: normalizeOs(p.os),
    route: p.route,
    rtt_ms: p.rtt_ms,
    ip,
    lan_ip: p.lan_ip,
    tailscale_ip: p.tailscale_ip,
    initial_password: clean,
    fingerprint: "TOFU",
    tailscale_user: p.tailscale_user ?? undefined,
  };
}

export async function persistRecentPeer(peer: PeerDevice): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("record_recent_peer", {
    record: {
      id: peer.id,
      name: peer.name,
      ip: peer.ip,
      os: peer.os,
      route: peer.route,
      last_connected_unix: Math.floor(Date.now() / 1000),
    },
  });
}

export interface AppConfig {
  device_name: string;
  server: {
    mode: "auto" | "direct_only" | "server_only";
    host: string;
    pubkey: string;
    port: number;
    insecure_dev: boolean;
  };
  network: {
    port: number;
    listen_scope: "both" | "tailscale_only" | "lan_only";
    prefer_lan: boolean;
  };
  security: {
    incoming_policy: "accepting" | "unattended_only" | "blocked";
    unattended_enabled: boolean;
    unattended_password_hash: string | null;
    allow_privacy_mode: boolean;
    show_active_border: boolean;
    whitelist_enabled: boolean;
    whitelist_device_ids: string[];
  };
  video: {
    preset: "speed" | "balanced" | "quality" | "custom";
    preferred_codec: "auto" | "h264" | "hevc" | "av1";
    target_fps: number;
    max_bitrate_kbps: number;
    yuv444: boolean;
    vsync: boolean;
    show_remote_cursor: boolean;
  };
  audio: {
    enabled_by_default: boolean;
    output_device: string | null;
  };
  keyboard: {
    mode: "translated" | "physical";
    map_cmd_ctrl: boolean;
  };
  ui: {
    language: string;
    theme: "dark" | "light" | "system";
    minimize_to_tray: boolean;
    start_with_system: boolean;
    ui_scale_percent: number;
    onboarding_completed: boolean;
  };
}

export interface DirEntryInfo {
  name: string;
  path: string;
  is_dir: boolean;
  size_bytes: number;
}

export const DEFAULT_APP_CONFIG: AppConfig = {
  device_name: "TailDesk-Workstation",
  server: { mode: "auto", host: "", pubkey: "", port: 443, insecure_dev: false },
  network: { port: 47800, listen_scope: "both", prefer_lan: true },
  security: {
    incoming_policy: "accepting",
    unattended_enabled: false,
    unattended_password_hash: null,
    allow_privacy_mode: false,
    show_active_border: true,
    whitelist_enabled: false,
    whitelist_device_ids: [],
  },
  video: {
    preset: "balanced",
    preferred_codec: "auto",
    target_fps: 60,
    max_bitrate_kbps: 40000,
    yuv444: false,
    vsync: false,
    show_remote_cursor: true,
  },
  audio: { enabled_by_default: false, output_device: null },
  keyboard: { mode: "translated", map_cmd_ctrl: true },
  ui: {
    language: "es",
    theme: "dark",
    minimize_to_tray: true,
    start_with_system: false,
    ui_scale_percent: 100,
    onboarding_completed: false,
  },
};

export async function testSignalServer(
  host: string,
  port: number,
  insecureDev: boolean
): Promise<string> {
  if (!isTauriRuntime()) return `Conexión OK (demo://${host}:${port}) en 12 ms`;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<string>("test_signal_server", { host, port, insecureDev });
}

export async function fetchConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) return DEFAULT_APP_CONFIG;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(config: AppConfig): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("save_config", { config });
}

export async function setUnattendedPassword(password: string): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("set_unattended_password", { password });
}

export async function disableUnattendedPassword(): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("disable_unattended_password");
}

export async function getDefaultDir(): Promise<string> {
  if (!isTauriRuntime()) return ".";
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<string>("get_default_dir");
}

export async function listLocalDir(path?: string): Promise<DirEntryInfo[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<DirEntryInfo[]>("list_local_dir", { path: path ?? null });
}

export interface DeviceModules {
  screen: boolean;
  kvm: boolean;
  clipboard: boolean;
  files: boolean;
  audio: boolean;
}

export interface PairedDevice {
  id: string;
  name: string;
  os: string;
  ip: string;
  port: number;
  paired_at_unix: number;
  modules: DeviceModules;
}

export async function getPairingCode(): Promise<string> {
  if (!isTauriRuntime()) return "482 917";
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<string>("get_pairing_code");
}

export async function rotatePairingCode(): Promise<string> {
  if (!isTauriRuntime()) return "739 204";
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<string>("rotate_pairing_code");
}

export async function listPairedDevices(): Promise<PairedDevice[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<PairedDevice[]>("list_paired_devices");
}

export async function pairDevice(
  ip: string,
  port: number,
  code: string,
  name: string,
  os: string
): Promise<PairedDevice> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<PairedDevice>("pair_device", { ip, port, code, name, os });
}

export async function updatePairedModules(
  id: string,
  modules: DeviceModules
): Promise<PairedDevice[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<PairedDevice[]>("update_paired_modules", { id, modules });
}

export async function unpairDevice(id: string): Promise<PairedDevice[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<PairedDevice[]>("unpair_device", { id });
}

export interface ShellOutputInfo {
  stdout: string;
  stderr: string;
  exit_code: number;
}

export async function remoteExecShell(command: string): Promise<ShellOutputInfo> {
  if (!isTauriRuntime()) {
    return { stdout: `demo$ ${command}\nOK`, stderr: "", exit_code: 0 };
  }
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<ShellOutputInfo>("remote_exec_shell", { command });
}

export async function pushClipboardText(text: string): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("push_clipboard_text", { text });
}

export function normalizeDeviceQuery(raw: string): string {
  return raw.replace(/[\s-]+/g, "").trim();
}
