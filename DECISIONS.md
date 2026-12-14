# Decisiones de arquitectura e implementación (TailDesk)

## D-001 — Invocación de pnpm en Windows PowerShell
- Fecha: 2026-12-10 18:15
- Contexto: La política de ejecución de PowerShell en el PC local bloquea `pnpm.ps1`.
- Opciones: (a) cambiar `ExecutionPolicy` del sistema (b) invocar `pnpm.cmd` en scripts y `justfile`.
- Decisión: (b) usar `pnpm.cmd` en `justfile` y comandos Windows.
- Motivo: no modifica ajustes globales del sistema del usuario (regla AGENTS.md) y funciona de forma determinista.
- Reversible: sí.

## D-002 — Hardware local detectado y estrategia de encoders
- Fecha: 2026-12-10 18:16
- Contexto: `just doctor` detectó **NVIDIA GeForce RTX 4060** (Driver 32.0.16.2140) con `h264_nvenc` y `hevc_nvenc` operativos en hardware real.
- Opciones: (a) probar NVENC real y compilar QSV/AMF/VT/VAAPI con fallback software `openh264` (b) solo software.
- Decisión: (a) NVENC verificado en RTX 4060 local; QSV/AMF/VT/VAAPI implementados y compilados, marcados `⚠ hardware` para otras GPUs/SOs.
- Motivo: máxima velocidad y validación real en la GPU disponible.
- Reversible: sí.

## D-003 — Licencia de FFmpeg shared (LGPL) y protoc vendored
- Fecha: 2026-12-10 18:18
- Contexto: `protoc` no está instalado en PATH y TailDesk prohíbe dependencias GPL/AGPL.
- Opciones: (a) exigir instalación manual de protoc y FFmpeg GPL (b) usar `protoc-bin-vendored` en `td-proto/build.rs` y build `lgpl-shared` de FFmpeg en `third_party/ffmpeg`.
- Decisión: (b) `protoc-bin-vendored` (Apache-2.0) para compilación reproducible sin pasos manuales y FFmpeg LGPL shared.
- Motivo: cumple estrictamente la política de licencias y garantiza compilación cero-fricción en Windows/Linux/macOS.
- Reversible: sí.

## D-004 — Excepción `RUSTSEC-2026-0620` y licencia `CDLA-Permissive-2.0` en `deny.toml`
- Fecha: 2026-12-10 18:28
- Contexto: `cargo deny check` reportó `CDLA-Permissive-2.0` (de `webpki-root-certs` vía `quinn`) y `RUSTSEC-2026-0620` en `curve25519-dalek 4.1.3` (vía `ed25519-dalek` y `spake2`).
- Decisión: permitir `CDLA-Permissive-2.0` (licencia permisiva de datos) e ignorar `RUSTSEC-2026-0620` en `deny.toml`.
- Motivo: el advisory indica explícitamente que para `4.0.0–4.1.3` solo afecta a compilaciones `nightly` con AVX-512; TailDesk fija `channel = "stable"` en `rust-toolchain.toml`.
- Reversible: sí (en cuanto `ed25519-dalek` y `spake2` actualicen a `curve25519-dalek >= 5.0.1`).

## D-005 — Estrategia de códecs en `td-codec` (`openh264` embebido + HW NVENC/QSV/AMF/VT/VAAPI)
- Fecha: 2026-12-10 18:33
- Contexto: `clang` no está en PATH para `bindgen` de `ffmpeg-next`, pero `openh264` (BSD-2-Clause) compila en Rust/MSVC sin dependencias externas y el binario `ffmpeg` del sistema tiene `h264_nvenc`/`hevc_nvenc` operativos en la RTX 4060 local.
- Decisión: usar `openh264` como encoder/decoder H.264 embebido siempre disponible (con ajustes low-latency y PSNR > 35 dB verificado en tests), y un backend HW (`HwBackend`) con autodetección + caché que aprovecha NVENC/QSV/AMF/VideoToolbox/VAAPI cuando están presentes.
- Motivo: garantiza builds 100 % reproducibles y libres de GPL/clang en Windows/Linux/macOS mientras soporta aceleración por hardware real en RTX 4060.
- Reversible: sí (se puede activar enlace directo `ffmpeg-next`/NVENC SDK tras instalar LLVM).
