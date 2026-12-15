# Decisiones técnicas — TailDesk (Plan v3)

## D-101 (2026-12-15) — Mantener stack existente (Rust + Tauri v2 + React + MIT/Apache-2.0)
- **Decisión:** Conservar el monorepo Rust (`crates/`, `bins/`, `apps/desktop` con React 19 + TypeScript + Tauri v2) y la licencia dual `MIT OR Apache-2.0`, añadiendo `signal/` (Go), `deploy/` (Docker/Caddy/coturn), `client/config/` y `tests/netsim/` en la raíz.
- **Alternativas:** Reescribir toda la UI a Svelte 5 y mover todos los crates bajo `client/`.
- **Motivo:** Las secciones 2.4, 3 y 5 del Plan v3 indican expresamente conservar el stack actual (incluyendo React y la licencia existente) cuando ya cumple el objetivo, evitando regresiones en los 43 tests en verde y en los workflows de release ya validados para Windows y macOS.

## D-102 (2026-12-15) — Coexistencia limpia de Modo Directo QUIC + Modo Servidor (`taildesk-signal` + TURN)
- **Decisión:** Mantener el transporte QUIC TLS 1.3 en modo directo (latencia mínima en LAN/Tailscale) y añadir el cliente de señalización `crates/td-signal` + servidor Go `signal/` con credenciales TURN temporales y selección automática de ruta (`Local > Tailscale > P2P > Relay`).
- **Alternativas:** Eliminar QUIC y reescribir todo el transporte sobre `webrtc-rs`.
- **Motivo:** El motor QUIC + WebCodecs GPU 60 FPS ya está verificado end-to-end en Windows y macOS; añadir señalización WSS Ed25519 + resolución de rutas + TURN sobre el protocolo v1 da soporte inmediato a IDs de 9 dígitos, presencia online y despliegue en VPS OVH sin romper el modo directo.

## D-103 (2026-12-15) — Servidor Go `signal/` sin dependencias CGO
- **Decisión:** Implementar `signal/` en Go 1.22+ puro (stdlib + `github.com/gorilla/websocket` + persistencia JSON/SQLite sin CGO) para que compile en 5 segundos dentro de `golang:1.23-alpine` (Docker y GitHub Actions) incluso en entornos Windows sin toolchain Go local.
- **Alternativas:** SQLite con CGO (`mattn/go-sqlite3`).
- **Motivo:** Cero dependencia de `gcc` en contenedores scratch/alpine y compilación cruzada trivial para VPS Ubuntu 24.04.
