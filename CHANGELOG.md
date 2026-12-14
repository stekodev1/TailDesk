# Changelog

Todos los cambios notables de TailDesk se documentarán aquí siguiendo [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [0.1.0] - 2026-12-10

### Added
- **Fase 0 — Bootstrap**: workspace Rust (18 crates + 3 binarios), app Tauri 2 + React + TS + Tailwind, `justfile`, `deny.toml`, `scripts/doctor.ps1`, `scripts/setup-ffmpeg.ps1`, CI GitHub Actions y documentación base.
- **Fase 1 — Protocolo y transporte**: `proto/taildesk.proto` (`td-proto`), identidad Ed25519 + ID de 9 dígitos + huella + TOFU pinning + SPAKE2 + Argon2id + rate limiter (`td-crypto`), QUIC `quinn` con verificador TLS por huella, canales priorizados (`p99 < 5 ms` input bajo carga de archivo), fragmentación binaria de datagramas con proptest y `td-cli ping` / `bench-net` (`9.28 Gbps`, `0.116 ms` RTT en loopback release).
- **Fase 2 — Captura**: trait `ScreenCapturer`, Windows DXGI Desktop Duplication + fallback GDI, caché de formas de cursor, detector de pantalla estática, módulos Linux/macOS y `td-testkit` sintético.
- **Fase 3 — Códec y render**: autodetección HW con caché (`hevc_nvenc`, `h264_nvenc` verificados en RTX 4060 real), `openh264` 0.9.10 low-latency (PSNR > 35 dB), conversión BT.709 BGRA↔NV12, shader WGSL NV12→RGB + tokens `theme.rs` (`td-render`), pipeline vídeo E2E `td-host`→`td-client` y `td-cli codecs` / `latency`.
- **Fase 4 — Entrada remota**: `td-input` con Windows `SendInput` (scancodes + virtual desk), tabla cruzada USB HID Win/Mac/Linux (incluyendo Ñ y AltGr), `PressedStateTracker` + `ReleaseAll` y estado de cursor sin doble puntero.
- **Fase 5 — App de escritorio y diseño**: sistema de diseño completo (Sección 13: tokens oscuro/claro, contraste WCAG AA verificado con Vitest, librería UI + `/_design`), puente Tauri 2, i18n ES/EN, pantallas Home, Sesión (toolbar flotante, métricas, archivos, chat), Ajustes, Petición entrante, Indicador activo, Onboarding y `td-discovery` (Tailscale LocalAPI + happy eyeballs + restricción de escucha).
- **Fase 6 — Funciones de sesión**: `td-clipboard` (texto/imagen/archivos anti-bucle), `td-files` (transferencia reanudable tras corte con SHA-256 y políticas de conflicto) y `td-audio` (48 kHz estéreo 10 ms + jitter buffer 20–60 ms).
- **Fase 7 — Servicio del sistema**: `td-ipc`, `td-service`, `td-agent`, scripts Windows SCM/SAS/firewall y unidades systemd/udev/LaunchDaemon.
- **Fase 8 — Rendimiento**: `td-rate` (GCC simplificado, FEC Reed-Solomon adaptativo, auto-downshift DERP, `BufferPool`) e informe `docs/LATENCY.md`.
- **Fase 9 — Seguridad y grabación**: `td-recorder` (formato `.tdrec` grabar/reproducir 30 s), `AuditLog` JSONL, exportador de diagnóstico sin secretos y `docs/SECURITY.md`.
- **Fase 10 — Empaquetado**: `.github/workflows/release.yml`, `scripts/build-portable.ps1` y `packaging/README.md`.
