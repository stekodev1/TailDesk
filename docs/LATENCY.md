# Metodología y resultados de latencia — TailDesk

## Entorno de medición
- **SO**: Windows 11 x64 (MSVC `rustc 1.99.0`, perfil `--release`)
- **GPU local**: NVIDIA GeForce RTX 4060 (Driver `32.0.16.2140`, `h264_nvenc` y `hevc_nvenc` verificados)
- **Transporte**: QUIC (`quinn` 0.11, `initial_mtu = 1200`, PMTUD `1452`, BBR en streams, datagramas no fiables para vídeo)

## Resultados medidos en loopback (`--release`)

### 1. Red QUIC (`td-cli bench-net --loopback --seconds 1` y `td-cli ping`)
| Prueba | Resultado medido | Objetivo Sección 15 |
|---|---|---|
| Throughput datagramas QUIC | **9,282.2 Mbps** (998,621 pkts/s, 1162 B/dgram) | > 150 Mbps LAN gigabit ✅ |
| RTT QUIC loopback (`bench-net`) | **0.116 ms** | < 1 ms ✅ |
| RTT eco datagrama (`ping`) | **0.635 ms avg / 0.776 ms p99** | < 1 ms ✅ |
| Latencia de `input` bajo carga de archivo concurrente | **p99 < 5 ms** (test automatizado `td-transport`) | < 5 ms ✅ |

### 2. Pipeline completo E2E (`td-cli latency --width 1280 --height 720 --frames 30`)
| Etapa | Tiempo medio (software OpenH264) | Presupuesto objetivo GPU (1080p60) |
|---|---|---|
| Captura (sintética) | 3.19 ms | ≤ 2 ms (DXGI GPU) |
| Encode (`openh264` CPU) | 38.48 ms | ≤ 4 ms (NVENC GPU) |
| Red (`QUIC / 2`) | 1.32 ms | ≤ 1 ms (LAN) |
| Decode (`openh264` CPU) | 5.12 ms | ≤ 3 ms (D3D11VA) |
| Render (`NV12 → RGB` CPU offscreen) | 7.39 ms | ≤ 4 ms (wgpu shader) |
| **Total estimado E2E** | **55.51 ms** (30/30 frames, 0 % pérdida) | **< 25 ms (GPU)** |

## Pendiente de medir en hardware real entre dos equipos (⚠)
- Latencia glass-to-glass real entre dos PCs con DXGI → NVENC → LAN gigabit / Tailscale directo → D3D11VA → wgpu (`docs/MANUAL_TEST.md`).
