# Arquitectura General — TailDesk

TailDesk combina dos modos complementarios sobre un núcleo unificado en **Rust + Tauri v2 + React**:

1. **Modo directo P2P (LAN / Tailscale / localhost)**:
   - Descubrimiento automático LAN (UDP `47801`) + Tailscale CLI/ifconfig.
   - Conexión directa QUIC TLS 1.3 en UDP `47800` con streams independientes para control/chat/portapapeles, input (ratón/teclado/KVM 125 Hz), vídeo H.264 60 FPS (decodificado en GPU vía WebCodecs) y archivos/terminal.
2. **Modo servidor propio (`signal/` Go + `coturn` + `Caddy`)**:
   - Registro Ed25519 con IDs persistentes de 9 dígitos, presencia online y credenciales TURN temporales HMAC-SHA1.
   - Desplegable hoy en local con `deploy/docker-compose.dev.yml` y en VPS OVH Ubuntu 24.04 con `sudo ./deploy/install.sh`.

Consulta los diagramas visuales en [docs/assets/architecture.svg](assets/architecture.svg) y [docs/PROTOCOLO.md](PROTOCOLO.md).
