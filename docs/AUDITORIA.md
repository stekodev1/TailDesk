# Auditoría inicial del repositorio — TailDesk (Plan v3)

Fecha: 2026-12-15

## 1. Inventario de lo existente
- **Núcleo Rust (`crates/` — 18 crates, `edition = 2021`, `rustc 1.99.0`)**:
  - `td-common`: constantes de marca, configuración TOML (`AppConfig`), rutas multiplataforma, auditoría y errores.
  - `td-proto`: protocolo Protobuf v1 (auth, vídeo, input, chat, portapapeles, archivos, monitores, calidad).
  - `td-crypto`: identidad Ed25519 persistente, TOFU pinning, Argon2id, SPAKE2 y `AuthRateLimiter`.
  - `td-transport`: servidor/cliente QUIC (`quinn`) con TLS 1.3 obligatorio, streams tipados y datagramas.
  - `td-capture`: Windows DXGI Desktop Duplication + fallback GDI; macOS CoreGraphics `CGDisplayCreateImage` en memoria + fallback `screencapture -x -C`.
  - `td-codec`: OpenH264 software + detección de encoders HW (`NVENC`, `QSV`, `AMF`, `VideoToolbox`).
  - `td-input`: `SendInput` (Windows), `CGEvent` con `CGEventSetFlags` + `CGEventKeyboardSetUnicodeString` (macOS), mapa USB HID completo y motor KVM de cruce de borde a 125 Hz.
  - `td-discovery`: descubrimiento Tailscale (CLI + fallback `ifconfig`), filtro de IPs públicas (`is_allowed_listen_ip`) y beacon LAN UDP `47801`.
  - `td-audio`, `td-clipboard`, `td-files`, `td-rate`, `td-recorder`, `td-render`, `td-ipc`, `td-host`, `td-client`, `td-testkit`.
- **Binarios (`bins/`)**: `td-service`, `td-agent`, `td-cli`.
- **App de escritorio (`apps/desktop`)**: Tauri v2 + React 19 + TypeScript + Vite + Tailwind, con UI nativa macOS HIG (`tauri.macos.conf.json`) y Windows 11 Fluent, WebCodecs GPU `VideoDecoder` a 60 FPS, emparejamiento 6 dígitos, gestor de archivos 2 paneles, portapapeles universal y terminal remota.
- **Web oficial (`apps/website`)**: landing page lista para Vercel.
- **Pruebas actuales**: 43/43 tests Rust (`cargo nextest`) + 2/2 tests frontend (`vitest`) en verde; 0 marcadores `TODO`/`FIXME`/`todo!()`/`unimplemented!()`.

## 2. Qué se reutiliza, qué se refactoriza y qué se añade nuevo
- **Se mantiene (Regla de stack, sección 2.4 y 5)**:
  - Rust + Tauri v2 + React/TypeScript + licencia dual **MIT / Apache-2.0**.
  - Modo directo QUIC TLS 1.3 (localhost / LAN / Tailscale) + motor WebCodecs GPU 60 FPS + KVM 125 Hz + captura Windows/macOS.
- **Se añade nuevo (Plan v3)**:
  1. **`signal/`**: servidor de señalización propio en Go 1.22+ (WSS `/ws`, protocolo v1, Ed25519 challenge-response, IDs persistentes de 9 dígitos, presencia, credenciales TURN HMAC-SHA1, rate limiting, `/health`, `/metrics`, `Dockerfile` y tests `-race`).
  2. **`crates/td-signal`**: cliente Rust de señalización (WS/WSS), registro Ed25519, presencia, máquina de estados completa (`Idle → Resolving → Signaling → Authenticating → AwaitingApproval → Negotiating → Connected → Reconnecting → Closed`), código de verificación de 6 caracteres (`SHA-256(fp_A || fp_B)`) y HMAC-SHA256 ligado a huellas TLS/DTLS.
  3. **`deploy/`**: `docker-compose.dev.yml`, `docker-compose.yml`, `Caddyfile`, `Caddyfile.dev`, `coturn/turnserver.conf.template`, `install.sh`, `update.sh`, `backup.sh`, `healthcheck.sh`, `.env.example`.
  4. **`tests/netsim/`**: simulación de red (NAT normal, NAT simétrico, pérdida/latencia `tc netem`) y workflow `.github/workflows/netsim.yml`.
  5. **UI completa (sección 7) y funciones (sección 14)**: contraseña temporal (ver/copiar/regenerar), estado del servidor en sidebar, Ajustes → Red con servidor propio + botón **Probar conexión**, popup entrante con código de verificación de 6 caracteres y permisos granulares, historial de sesiones con exportación CSV, libreta con importar/exportar JSON, y acciones de energía remotas.
  6. **CI/CD & Documentación completa**: `gitleaks`, comprobación `TODO`/`FIXME`, tests Go en CI, autoactualización `latest.json` y documentación final (`USUARIO.md`, `DIA-VPS.md`, `DESARROLLO.md`, `ARQUITECTURA.md`, `PROTOCOLO.md`, `SEGURIDAD.md`, `BENCHMARKS.md`, `PRUEBAS-MANUALES.md`).
