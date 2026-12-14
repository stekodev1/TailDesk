# Empaquetado e instalación de TailDesk (Fase 10)

## Windows
- **Instalador (NSIS/MSI)**: generado vía `just bundle` o `.github/workflows/release.yml`. Instala binarios, registra `TailDeskService` (`scripts/dev-install-service.ps1`), añade regla de firewall UDP `47800` solo en perfiles Privado/Dominio y configura `SoftwareSASGeneration`.
- **Modo portable**: `scripts/build-portable.ps1` genera `TailDesk-Portable.exe` sin requerir permisos de administrador (avisa de limitaciones de UAC/pantalla de login).
- **Firma de código**: configurar `TAURI_SIGNING_PRIVATE_KEY` (minisign para auto-updater) y certificado Authenticode opcional en GitHub Actions Secrets.

## Linux
- **AppImage y `.deb`**: generados en CI (`ubuntu-latest`). Incluye `packaging/linux/taildesk.service` (systemd) y `packaging/linux/99-taildesk-uinput.rules` (udev para `/dev/uinput`).

## macOS
- **`.dmg`**: generado en CI (`macos-latest`). Incluye `packaging/macos/dev.taildesk.service.plist` (LaunchDaemon). La firma y notarización con Apple Developer ID se configuran mediante `APPLE_CERTIFICATE` y `APPLE_ID` en GitHub Secrets (opcional para `v0.1.0`).
