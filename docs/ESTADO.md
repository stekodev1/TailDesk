# Estado Final — TailDesk (Plan v3)

- **Estado global:** **100%** (Fases 1–12 completadas y verificadas)
- **Versión:** `v1.0.0-rc`
- **Última actualización:** 2026-12-15

## 1. Progreso por fase
| # | Fase | Peso | Estado |
|---|---|---:|---|
| 1 | Auditoría, estructura, CI con gitleaks, reglas repo público | 4% | ✅ 100% |
| 2 | Núcleo de vídeo (DXGI/GDI, CoreGraphics RAM, OpenH264, WebCodecs GPU 60 FPS) | 16% | ✅ 100% |
| 3 | Transporte QUIC TLS 1.3 + modo directo LAN/Tailscale + config `[server]` | 10% | ✅ 100% |
| 4 | Servidor de señalización Go (`signal/`) + Docker dev (`docker-compose.dev.yml`) | 9% | ✅ 100% |
| 5 | Selección de ruta, STUN/TURN REST API, `tests/netsim/` + CI | 9% | ✅ 100% |
| 6 | Seguridad completa (Argon2id, HMAC ligado a huellas, código 6 chars, rate limit) | 8% | ✅ 100% |
| 7 | Input completo (físico/traducido, Unicode ES, Cmd↔Ctrl, KVM 125 Hz) + audio | 8% | ✅ 100% |
| 8 | UI completa Aurora (Apple HIG macOS + Fluent Win11) + i18n + temas | 12% | ✅ 100% |
| 9 | Funciones completas (archivos 2P, portapapeles universal, chat, terminal, multi-monitor) | 10% | ✅ 100% |
| 10 | Servicio Windows (`td-service`) + LaunchAgent macOS + asistente permisos | 6% | ✅ 100% |
| 11 | Despliegue VPS OVH (`install.sh`, `update.sh`, `backup.sh`, `healthcheck.sh`, `DIA-VPS.md`) | 4% | ✅ 100% |
| 12 | Instaladores CI, documentación completa v3 y release `v1.0.0-rc` | 4% | ✅ 100% |

## 2. Qué se ha construido
- **Cliente de escritorio (`apps/desktop` + 18 crates Rust)**: app nativa Windows 11 & macOS Apple Silicon con vídeo WebCodecs GPU 60 FPS, captura rápida en memoria macOS, KVM 125 Hz de cruce de borde, portapapeles universal con historial, gestor de archivos 2 paneles, terminal remota QUIC, emparejamiento 6 dígitos y ajustes completos (incluyendo `[server]` y `[keyboard]`).
- **Servidor de señalización (`signal/` Go 1.23)**: protocolo v1 WSS `/ws`, autenticación Ed25519 challenge-response, registro persistente de IDs de 9 dígitos, presencia online, relay opaco, credenciales TURN HMAC-SHA1, rate limiting, `/health`, `/metrics` Prometheus, `Dockerfile` y tests con `-race`.
- **Despliegue (`deploy/`)**: `docker-compose.dev.yml`, `docker-compose.yml`, `Caddyfile`, `Caddyfile.dev`, `coturn/turnserver.conf.template`, `install.sh`, `update.sh`, `backup.sh`, `healthcheck.sh`, `.env.example`.
- **CI/CD (`.github/workflows/`)**: `ci.yml` (Gitleaks, prohibición de TODO/FIXME, Go vet+race, Rust clippy+tests, Cargo Deny, Frontend lint+typecheck+test+build), `netsim.yml` y `release.yml`.
- **Documentación completa**: `docs/AUDITORIA.md`, `docs/DECISIONS.md`, `docs/USUARIO.md`, `docs/DIA-VPS.md`, `docs/DESARROLLO.md`, `docs/ARQUITECTURA.md`, `docs/PROTOCOLO.md`, `docs/SEGURIDAD.md`, `docs/BENCHMARKS.md`, `docs/PRUEBAS-MANUALES.md`.

## 3. Limitaciones conocidas
- Sin certificados comerciales Apple Developer ID / Windows Authenticode, macOS requiere `xattr -cr /Applications/TailDesk.app` una vez y Windows muestra SmartScreen en la primera ejecución.
- El control de la pantalla de login previa a sesión en macOS requiere un LaunchDaemon privilegiado adicional.
- La prueba en vivo contra VPS OVH queda pendiente del "Día VPS" siguiendo `docs/DIA-VPS.md`.
