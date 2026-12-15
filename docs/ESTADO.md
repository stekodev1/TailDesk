# Estado actual — TailDesk (Plan v3)

- **Fase actual:** Fase 1/12 completada → iniciando Fase 2–4
- **Progreso global:** 4%
- **Última actualización:** 2026-12-15

## Progreso por fase
| # | Fase | Peso | Estado |
|---|---|---:|---|
| 1 | Auditoría, estructura, CI básica, reglas repo público | 4% | ✅ Completada |
| 2 | Núcleo de vídeo (captura + HW/SW + render GPU) | 16% | ⏳ En curso |
| 3 | Transporte + modo directo + cliente señalización | 10% | ⬜ Pendiente |
| 4 | Servidor de señalización Go (`signal/`) + Docker dev | 9% | ⬜ Pendiente |
| 5 | Selección de ruta, STUN/TURN, reconexión, `tests/netsim/` | 9% | ⬜ Pendiente |
| 6 | Seguridad completa (sección 10) + `docs/SEGURIDAD.md` | 8% | ⬜ Pendiente |
| 7 | Input completo (físico/traducido, Cmd↔Ctrl) + audio | 8% | ⬜ Pendiente |
| 8 | UI completa (sección 7) + i18n + temas | 12% | ⬜ Pendiente |
| 9 | Funciones completas (sección 14: libreta, historial, power) | 10% | ⬜ Pendiente |
| 10 | Servicio Windows + LaunchAgent y onboarding macOS | 6% | ⬜ Pendiente |
| 11 | Despliegue VPS OVH (`deploy/` scripts + `docs/DIA-VPS.md`) | 4% | ⬜ Pendiente |
| 12 | Instaladores, updater, docs finales, benchmarks y `v1.0.0-rc` | 4% | ⬜ Pendiente |

## Qué funciona hoy
- Modo directo QUIC TLS 1.3 (localhost / LAN / Tailscale) con descubrimiento UDP 47801 + Tailscale.
- Vídeo WebCodecs GPU 60 FPS, captura DXGI/GDI (Windows) y CoreGraphics en memoria (macOS).
- KVM 125 Hz, Portapapeles Universal, Archivos 2 paneles, Terminal Remota QUIC y emparejamiento 6 dígitos.
- 43/43 tests Rust + 2/2 tests Vitest en verde.

## Qué falta
- Servidor Go `signal/` + `deploy/` Docker dev/prod + scripts VPS OVH.
- Cliente Rust `td-signal` + configuración `[server]` en `AppConfig` + UI de servidor y contraseña temporal.
- Tests de seguridad sección 10, `tests/netsim/`, historial CSV, libreta JSON y documentación v3 completa.
