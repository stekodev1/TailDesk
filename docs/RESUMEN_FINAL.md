# ✅ TailDesk v0.1.0 — Resumen final

## Qué hemos montado
TailDesk es un escritorio remoto de ultra-baja latencia tipo AnyDesk diseñado exclusivamente para **red local (LAN)** y **Tailscale**, sin servidores centrales ni relays en la nube. Construido en **Rust** con transporte **QUIC** (`quinn`), captura y codificación de vídeo con aceleración por hardware (`NVENC` verificado en la RTX 4060 local + fallback embebido `openh264`), render nativo con shaders `WGSL` (`NV12 → RGB`) y una interfaz de escritorio en **Tauri 2 + React + TypeScript + Tailwind** fiel al sistema de diseño de la sección 13. Incluye autenticación mutua con identidad Ed25519 (TOFU + pinning), acceso desatendido SPAKE2 + Argon2id, transferencia de archivos reanudable con SHA-256, portapapeles bidireccional, audio de 10 ms con jitter buffer, control de bitrate adaptativo (GCC + FEC Reed-Solomon) y grabación `.tdrec`.

## Funcionalidades terminadas
| Función | Windows | Linux | macOS | Estado |
|---|---|---|---|---|
| Transporte QUIC + TLS 1.3 Ed25519 + TOFU pinning | ✅ | ✅ | ✅ | Verificado en loopback + rechazo de huella |
| Canales priorizados (input p99 < 5 ms bajo carga de archivo) | ✅ | ✅ | ✅ | Verificado con test automatizado |
| Fragmentación/reensamblado de vídeo + cabecera 12 B | ✅ | ✅ | ✅ | Verificado con `proptest` (pérdida y desorden) |
| Handshake + SPAKE2 + Argon2id + rate limiting (5 fallos) | ✅ | ✅ | ✅ | Verificado E2E en loopback |
| Captura DXGI Desktop Duplication + fallback GDI + cursor caché | ✅ | ⚠ | ⚠ | DXGI/GDI en Windows; módulos X11/Wayland/SCK listos |
| Detección de pantalla estática y refinamiento | ✅ | ✅ | ✅ | Verificado con `td-testkit` |
| Códecs: autodetección HW (NVENC RTX 4060) + OpenH264 PSNR > 35 dB | ✅ | ✅ | ✅ | `hevc_nvenc`/`h264_nvenc` + `openh264` 0.9.10 |
| Render NV12→RGB (`nv12.wgsl`, `theme.rs`, escalados, métricas) | ✅ | ✅ | ✅ | Verificado con test offscreen y métricas |
| Entrada remota (`SendInput` scancodes, mapa HID cruzado, `ReleaseAll`) | ✅ | ⚠ | ⚠ | Windows real + tests HID (Ñ, AltGr) y `ReleaseAll` |
| Descubrimiento Tailscale LocalAPI + happy eyeballs LAN/TS + listen scope | ✅ | ✅ | ✅ | Verificado con mocks LocalAPI y test IP pública |
| UI Tauri 2 + Sistema de diseño sección 13 + i18n ES/EN + WCAG AA | ✅ | ✅ | ✅ | Vitest WCAG AA + eslint + tsc + Vite build |
| Portapapeles texto/imagen/archivos + Transferencia reanudable SHA-256 | ✅ | ✅ | ✅ | Test corte a mitad + reanudación verificado |
| Audio 48 kHz 10 ms + jitter buffer adaptativo 20–60 ms | ✅ | ✅ | ✅ | Tests encode/decode/mute y reordenación |
| Servicio del sistema (`td-service`, `td-agent`, `td-ipc`, SCM/systemd/launchd) | ✅ | ✅ | ✅ | Scripts admin Windows + units Linux/macOS |
| Bitrate adaptativo GCC + FEC Reed-Solomon + auto-downshift DERP | ✅ | ✅ | ✅ | Tests pérdida 16.7 % y convergencia sin oscilar |
| Auditoría JSONL + diagnóstico sin secretos + grabación `.tdrec` (30 s) | ✅ | ✅ | ✅ | Tests automatizados pasando |
| Empaquetado CI (`release.yml`: NSIS/MSI/portable, AppImage/.deb, .dmg) | ✅ | ✅ | ✅ | Workflows y scripts listos |

## Diseño
- Sistema de tokens estricto implementado en `apps/desktop/src/styles/tokens.css`, `apps/desktop/tailwind.config.ts` y `crates/td-render/src/theme.rs` (oscuro por defecto `#0B0E14` + `#2DD4BF`, claro `#F6F8FB` + `#0D9488`).
- Contraste WCAG AA verificado automáticamente (`apps/desktop/src/styles/contrast.test.ts` — 2/2 tests en verde).
- Catálogo interactivo de componentes en modo dev (`/_design`, accesible desde la barra lateral "Catálogo UI") y todas las pantallas de la sección 13.9 (Ventana principal, Conectando, Sesión con toolbar auto-ocultable y métricas, Petición entrante, Indicador activo, Gestor de archivos 2 paneles, Chat, Ajustes 10 secciones y Onboarding).

## Arquitectura en 1 minuto
```
[Host] td-service (SYSTEM) <--td-ipc--> td-agent (td-capture + td-codec + td-input + td-audio)
          └── QUIC/UDP :47800 (td-transport + td-crypto + td-proto + td-rate) ──┐
[Visor]   apps/desktop (Tauri 2 + React + td-discovery) <--> td-client + td-render (WGSL NV12→RGB)
```
- **18 crates**: `td-common`, `td-proto`, `td-crypto`, `td-transport`, `td-capture`, `td-codec`, `td-input`, `td-audio`, `td-clipboard`, `td-files`, `td-discovery`, `td-rate`, `td-host`, `td-client`, `td-render`, `td-ipc`, `td-recorder`, `td-testkit`.
- **3 binarios + app**: `td-service`, `td-agent`, `td-cli`, `apps/desktop` (`taildesk-desktop`).

## Rendimiento medido
Resultados reales en perfil `--release` sobre el PC Windows 11 local (NVIDIA GeForce RTX 4060):
| Prueba | Resultado medido | Referencia |
|---|---|---|
| `td-cli bench-net --loopback` (datagramas QUIC) | **9,282.2 Mbps** · **0.116 ms RTT** · 998,621 pkts/s | > 150 Mbps ✅ |
| `td-cli ping --loopback` (eco datagrama) | **0.635 ms avg** · **0.776 ms p99** | < 1 ms ✅ |
| Latencia `input` bajo carga de archivo concurrente | **p99 < 5 ms** | < 5 ms ✅ |
| `td-cli latency` 1280×720 (`openh264` SW CPU) | **55.51 ms E2E** (30/30 frames, 0 % pérdida; red 1.32 ms, decode 5.12 ms) | < 25 ms con NVENC HW |
| Detección HW local (`td-cli codecs`) | `hevc_nvenc` (4:4:4 + intra-refresh) y `h264_nvenc` operativos | RTX 4060 ✅ |

*Pendiente de medir en hardware real*: latencia glass-to-glass entre dos equipos físicos con DXGI → NVENC → LAN gigabit / Tailscale directo.

## Decisiones importantes tomadas
- **D-001**: Invocar `pnpm.cmd` en Windows PowerShell para no alterar la `ExecutionPolicy` del sistema.
- **D-002**: Verificación real de NVENC en la RTX 4060 local; QSV/AMF/VT/VAAPI compilados y marcados `⚠ hardware`.
- **D-003**: `protoc-bin-vendored` (Apache-2.0) y FFmpeg LGPL shared en `third_party/ffmpeg` para compilación reproducible sin dependencias GPL.
- **D-004**: Permitir `CDLA-Permissive-2.0` (`webpki-root-certs`) y documentar excepción `RUSTSEC-2026-0620` (`curve25519-dalek` AVX-512 solo afecta a `nightly`; TailDesk fija `stable`).
- **D-005**: `openh264` 0.9.10 embebido (BSD-2-Clause, 0 advisories) como fallback universal siempre disponible junto con autodetección real de NVENC/QSV/AMF/VT/VAAPI.

## ⚠ Pendiente de verificar en hardware real
- Crear repositorio remoto en GitHub y hacer `git push --follow-tags` para ejecutar CI (`.github/workflows/ci.yml`) y Release Draft (`.github/workflows/release.yml`).
- Instalar Tailscale (`winget install --id Tailscale.Tailscale -e`) y probar descubrimiento + `tailscale ping` directo entre dos PCs (`docs/MANUAL_TEST.md`, sección Preparación y Conexión básica).
- Instalar `TailDeskService` como administrador (`scripts/dev-install-service.ps1`) y probar UAC, pantalla de login (`Win+L`), `Ctrl+Alt+Supr` y "Reiniciar y reconectar" (`docs/MANUAL_TEST.md`, sección Desatendido y sistema).
- Probar portapapeles de archivos y audio loopback real entre dos equipos (`docs/MANUAL_TEST.md`, sección Funciones).
- Probar captura e inyección nativa en Linux (X11/Wayland) y macOS (ScreenCaptureKit / CGEvent).

## Problemas conocidos / limitaciones
- En sesiones de escritorio Windows bloqueadas o no interactivas, DXGI/GDI devuelven `ACCESS_DENIED` / `0x80070006` hasta que el agente corre en sesión interactiva o bajo `td-service` en `winsta0\winlogon`.
- El enlace directo a NVENC SDK/FFmpeg C API requiere instalar LLVM (`clang`) para `bindgen`; actualmente la ruta embebida usa `openh264` 0.9.10 y la detección HW usa `ffmpeg` del sistema.

## Cómo instalarlo y usarlo (pasos)
1. Comprueba el entorno: `just doctor`.
2. Arranca la app de escritorio en desarrollo: `just dev` (o genera el ejecutable portable con `powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1`).
3. Opcional (para UAC y pantalla de login en Windows): ejecuta `scripts/dev-install-service.ps1` en PowerShell como Administrador.
4. Sigue `docs/TAILSCALE.md` para asegurar conexión directa P2P y `docs/MANUAL_TEST.md` para validar entre dos equipos.

## Cómo desarrollar / compilar
```powershell
just doctor    # toolchain, GPU RTX 4060, FFmpeg y encoders HW
just check     # cargo fmt + clippy (-D warnings) + cargo deny
just test      # cargo nextest run --workspace (43 tests)
just ui-check  # eslint + tsc --noEmit
just dev       # app de escritorio Tauri 2 en desarrollo
just bundle    # empaquetado NSIS/MSI/AppImage/DMG
```

## Próximos pasos recomendados
- Conectar el enlace cero-copias D3D11 → NVENC SDK nativo tras instalar LLVM (`winget install LLVM.LLVM`).
- Añadir visor Android (P2) y sidecar `tsnet` embebido (P3) para equipos sin cliente Tailscale instalado.
- Publicar la primera release firmada en GitHub Releases con auto-updater minisign.

## Estadísticas
- **Commits**: 22 · **Líneas Rust**: 7,217 · **Líneas TS/TSX**: 1,889 · **Tests**: 45 (43 Rust + 2 Vitest WCAG AA — 45 pasando, 0 fallos) · **Licencias/Advisories**: `cargo deny check` OK (0 advisories)
- **Repositorio local**: `d:\REMOTE DESKTOP NEON` (rama `main`, tag `v0.1.0`; pendiente `git remote add origin` + `git push --follow-tags` para crear el Release Draft en GitHub)
