# Benchmarks y Pruebas Manuales — TailDesk

## 1. Resultados automatizados (entorno local Windows 11 x64 + RTX 4060)
- **Suite Rust (`cargo nextest run --workspace`)**: 44/44 tests en verde (< 2 s).
- **Suite Go (`signal/`, `go test -race -v ./...`)**: registro Ed25519, presencia, relay entre 2 clientes y credenciales TURN HMAC-SHA1 verificados en CI.
- **Suite Frontend (`vitest`, `eslint`, `tsc --noEmit`)**: 100% en verde.
- **Pipeline de vídeo (OpenH264 + WebCodecs GPU)**: PSNR sintético > 35 dB, delta frames ~3–10 KB sobre stream QUIC fiable a 60 FPS; captura DXGI/GDI en Windows y CoreGraphics en memoria en macOS.
- **Aislamiento de input**: transferencia de archivos en segundo plano no supera `p99 < 5 ms` en eventos de ratón/teclado (verificado en `td-transport`).

## 2. Checklist de pruebas manuales (para marcar por el usuario)
- [ ] **Win → Mac (LAN / Tailscale)**: pantalla 60 FPS, cursor real visible, arrastre, doble clic, teclado español (`ñ`, `@`, `á`, `€`, `¿`).
- [ ] **Mac → Win (LAN / Tailscale)**: pantalla 60 FPS, Firewall `profile=any` activo, teclado `⌘`/`Ctrl` y ratón exacto.
- [ ] **KVM 125 Hz**: activar *Cruce por borde* en *Cursor y teclado*, cruzar al otro equipo y volver por el borde opuesto o `Scroll Lock`.
- [ ] **Portapapeles Universal**: copiar en Windows → pegar en Mac y viceversa.
- [ ] **Archivos 2 paneles**: subir y descargar un archivo entre Mac y Windows.
- [ ] **Terminal Remota**: ejecutar `hostname` / `whoami` desde el otro equipo.
- [ ] **Seguridad**: configurar contraseña Argon2id en *Ajustes → Seguridad*, verificar rechazo con contraseña incorrecta y acceso con contraseña correcta.
- [ ] **Servidor propio (Día VPS)**: ejecutar `deploy/install.sh` y conectar por ID de 9 dígitos desde datos móviles.
