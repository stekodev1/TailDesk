<div align="center">

  <a href="https://github.com/stekodev1/TailDesk/releases/latest">
    <img src="docs/assets/banner.svg" alt="TailDesk — All your computers working as one desk" width="100%" />
  </a>

  <br />

  <h3>
    <b>All your computers working as one desk.</b><br />
    <sub>60 FPS GPU Remote Screen · 125 Hz Edge-Crossing KVM · Universal Clipboard · 2-Panel Files · Remote Terminal</sub><br />
    <sub>Direct P2P over LAN &amp; Tailscale · Zero Relays · Zero Accounts · 100% Free &amp; Open-Source</sub>
  </h3>

  <p>
    <a href="https://github.com/stekodev1/TailDesk/releases/latest">
      <img src="https://img.shields.io/github/v/release/stekodev1/TailDesk?style=for-the-badge&color=14B8A6&label=Release" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Rust-QUIC%20TLS%201.3-orange?style=for-the-badge&logo=rust" alt="Rust + QUIC TLS 1.3" />
    <img src="https://img.shields.io/badge/Auth-Argon2id%20%2B%20Ed25519-7C5CFF?style=for-the-badge" alt="Argon2id + Ed25519" />
    <a href="LICENSE-MIT">
      <img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-22C55E?style=for-the-badge" alt="MIT / Apache-2.0" />
    </a>
  </p>

  <br />

  <p>
    <a href="https://github.com/stekodev1/TailDesk/releases/latest/download/TailDesk_1.0.3_x64-setup.exe">
      <img src="https://img.shields.io/badge/⬇%20Download%20for%20Windows%2011%20(x64)-0078D6?style=for-the-badge&logo=windows11&logoColor=white" height="38" alt="Download for Windows" />
    </a>
    &nbsp;&nbsp;
    <a href="https://github.com/stekodev1/TailDesk/releases/latest/download/TailDesk_1.0.3_aarch64.dmg">
      <img src="https://img.shields.io/badge/⬇%20Download%20for%20macOS%20(Apple%20Silicon)-111827?style=for-the-badge&logo=apple&logoColor=white" height="38" alt="Download for macOS" />
    </a>
  </p>

  <p>
    <a href="#-quick-install">Quick Install</a> ·
    <a href="#-everything-in-one-unified-desk">Features</a> ·
    <a href="#-taildesk-vs-alternatives">Comparison</a> ·
    <a href="#-architecture">Architecture</a> ·
    <a href="#-build-from-source">Build from Source</a> ·
    <a href="SECURITY.md">Security</a>
  </p>

</div>

---

## ⚡ Everything in One Unified Desk

Put a **Mac and a Windows PC** side by side and use them as a single machine — or connect over Tailscale from anywhere. No subscriptions, no nag screens, no cloud relays, no accounts.

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🖱️ 125 Hz Edge-Crossing Software KVM</h3>
      Push your physical mouse past the left, right, top, or bottom edge of your screen to jump straight onto your paired Mac or PC over QUIC — with configurable edge resistance, pointer speed, and <code>Scroll Lock</code> instant return.
    </td>
    <td width="50%" valign="top">
      <h3>🖥️ 60 FPS GPU Remote Screen (WebCodecs)</h3>
      Streams raw H.264 NAL units over a dedicated reliable QUIC stream directly into hardware-accelerated <b>WebCodecs VideoDecoder</b> on <code>&lt;canvas&gt;</code>, with fast in-memory CoreGraphics capture on macOS and DXGI on Windows.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>📋 Automatic Universal Clipboard</h3>
      Copy text on Windows and paste it instantly on macOS (and vice versa) in the background with SHA-256 loop prevention, a live 15-item synced history, and 1-click remote push.
    </td>
    <td width="50%" valign="top">
      <h3>📁 2-Panel File Manager &amp; Remote Terminal</h3>
      Browse local and remote folders side-by-side to upload/download files directly over QUIC, and run native <b>PowerShell</b> (Windows) or <b>zsh</b> (macOS) commands from the built-in Remote Terminal.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🔗 6-Digit Pairing &amp; Modular Aurora UI</h3>
      Auto-discovers desktop machines on LAN (UDP 47801) and Tailscale. Pair once with a rotatable 6-digit code and toggle only the modules you want on each device.
    </td>
    <td width="50%" valign="top">
      <h3> Native macOS HIG &amp; ⊞ Windows 11 Fluent</h3>
      <b>macOS</b> gets real Apple traffic lights, translucent Overlay titlebar, SF Pro typography &amp; <code>⌘</code> shortcuts. <b>Windows 11</b> gets native Fluent caption buttons, Segoe UI Variable &amp; 1-click Firewall setup.
    </td>
  </tr>
</table>

---

## 📦 Quick Install

| Platform | Direct Download | Notes |
| :--- | :--- | :--- |
| **Windows 10 / 11 (x64)** | [**TailDesk_1.0.3_x64-setup.exe**](https://github.com/stekodev1/TailDesk/releases/latest/download/TailDesk_1.0.3_x64-setup.exe) · [MSI Installer](https://github.com/stekodev1/TailDesk/releases/latest/download/TailDesk_1.0.3_x64.msi) | Open TailDesk and click **Permitir UDP 47800** once to configure Windows Firewall automatically. |
| **macOS Apple Silicon (M1–M4)** | [**TailDesk_1.0.3_aarch64.dmg**](https://github.com/stekodev1/TailDesk/releases/latest/download/TailDesk_1.0.3_aarch64.dmg) | Drag to **Applications**, then follow the 10-second unsigned setup below. |

<details>
<summary><b> macOS First-Launch Setup (Unsigned Open-Source Build)</b></summary>

Because TailDesk is a 100% free community build without a paid Apple Developer notarization certificate, macOS Gatekeeper quarantines newly downloaded apps by default.

1. Drag **TailDesk** into `/Applications`.
2. Open **Terminal** and clear the quarantine flag once:
   ```bash
   xattr -cr /Applications/TailDesk.app
   ```
3. Open **TailDesk** and use the built-in **1-click macOS Permissions Assistant** to grant **Screen Recording** and **Accessibility**, then click **Reiniciar TailDesk**.

</details>

---

## ⚖️ TailDesk vs. Alternatives

| Capability | **TailDesk** | AnyDesk (Free) | RustDesk (Public) |
| :--- | :---: | :---: | :---: |
| **Price & Limits** | ✅ **100% Free & Unlimited** | ❌ Nag screens & limits | ⚠️ Throttled public relay |
| **Third-Party Relay Servers** | ✅ **Zero (Direct P2P)** | ❌ Closed relays | ⚠️ Public / self-hosted |
| **125 Hz Edge-Crossing KVM** | ✅ **Built-in (Win ↔ Mac)** | ❌ No | ❌ No |
| **Universal Clipboard &amp; Terminal** | ✅ **Built-in over QUIC** | ⚠️ Clipboard only | ⚠️ Clipboard only |
| **Encryption &amp; Auth** | ✅ **QUIC TLS 1.3 + Argon2id + Ed25519** | Proprietary TLS | TCP/UDP + NaCl |
| **Public Internet Exposure** | ✅ **Blocked automatically** | ❌ Exposed via ID servers | ❌ Exposed via ID servers |
| **Native OS UI (macOS / Win11)** | ✅ **Apple HIG + Win11 Fluent** | ❌ Legacy UI | ❌ Uniform Flutter UI |
| **License** | ✅ **MIT / Apache-2.0** | ❌ Closed source | AGPL-3.0 |

---

## 🏗 Architecture

<div align="center">
  <img src="docs/assets/architecture.svg" alt="TailDesk P2P QUIC Architecture" width="100%" />
</div>

<details>
<summary><b>📁 Workspace Structure (18 Rust Crates + Tauri 2 Desktop App + Vercel Website)</b></summary>

```text
taildesk/
├── crates/
│   ├── td-common      # Brand constants, TOML config, cross-platform paths
│   ├── td-proto       # Protobuf v1 wire protocol (auth, video, input, chat, clipboard)
│   ├── td-crypto      # Ed25519 identity, TOFU trust store, Argon2id, SPAKE2, rate limiter
│   ├── td-transport   # QUIC (quinn) server/client, TLS 1.3, typed streams & datagrams
│   ├── td-capture     # Windows DXGI/GDI auto-fallback & macOS CoreGraphics in-memory capture
│   ├── td-codec       # OpenH264 + NVENC / VideoToolbox detection
│   ├── td-input       # Windows SendInput, macOS CGEvent (flags + Unicode) & 125 Hz KVM engine
│   ├── td-discovery   # Tailscale CLI/ifconfig + UDP 47801 LAN discovery + IP scope guard
│   └── td-{audio,clipboard,client,files,host,ipc,rate,recorder,render,testkit}
├── apps/
│   ├── desktop        # Tauri 2 + React 19 + TypeScript + Tailwind (macOS HIG & Win11 Fluent)
│   └── website        # Ready-to-deploy Aurora product website for Vercel
├── bins/
│   ├── td-service     # Headless host service binary
│   ├── td-agent       # User-session agent binary
│   └── td-cli         # Diagnostics & benchmark CLI
└── docs/              # Architecture, security model, Tailscale setup guide
```

</details>

---

## 🛠 Build from Source

### Prerequisites
- **Rust** (stable toolchain)
- **Node.js 20+** and **pnpm 9+**
- **Windows**: Visual Studio Build Tools (MSVC) + WebView2
- **macOS**: Xcode Command Line Tools

```bash
# 1. Clone the repository
git clone https://github.com/stekodev1/TailDesk.git
cd taildesk-neon

# 2. Run all 43 Rust workspace tests
cargo test --workspace

# 3. Run the desktop app in development mode
pnpm -C apps/desktop install
pnpm -C apps/desktop tauri dev

# 4. Build native production installers (.exe / .msi on Windows, .dmg on macOS)
pnpm -C apps/desktop tauri build
```

---

## 🛡️ Security & Privacy

- **Zero Telemetry & Zero Cloud**: TailDesk never phones home, never collects analytics, and never routes traffic through external servers.
- **Strict IP Scope Guard**: Incoming connections from public Internet IPs are dropped automatically before authentication (`ListenScope::Both` permits only Tailscale `100.64.0.0/10`, `fd7a:115c:a1e0::/48` and private LAN ranges).
- **Responsible Disclosure**: See [SECURITY.md](SECURITY.md) for our complete security model and vulnerability reporting process.

---

## 📄 License

Dual-licensed under **[MIT](LICENSE-MIT)** or **[Apache-2.0](LICENSE-APACHE)** at your option. Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

<div align="center">
  <br />
  <sub>Built with 🦀 Rust, QUIC &amp; Tauri 2 · If TailDesk upgrades your desk, give it a ⭐!</sub>
</div>
