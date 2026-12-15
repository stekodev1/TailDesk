# Guía de Usuario — TailDesk

## 1. Instalación rápida

### Windows 10 / 11 (x64)
1. Descarga `TailDesk_<versión>_x64-setup.exe` (o `.msi`) desde [GitHub Releases](https://github.com/stekodev1/TailDesk/releases/latest).
2. Si aparece Windows SmartScreen (*"Windows protegió su PC"*), haz clic en **Más información → Ejecutar de todas formas** (compilación open-source sin certificado comercial).
3. Abre **TailDesk** y pulsa una vez **Permitir UDP 47800** en el aviso superior para abrir automáticamente el Firewall de Windows.

### macOS Apple Silicon (M1–M4)
1. Descarga `TailDesk_<versión>_aarch64.dmg` desde [GitHub Releases](https://github.com/stekodev1/TailDesk/releases/latest).
2. Arrastra **TailDesk** a la carpeta **Aplicaciones**.
3. Abre **Terminal** y ejecuta una sola vez (elimina la cuarentena de apps open-source sin notarizar):
   ```bash
   xattr -cr /Applications/TailDesk.app
   ```
4. Abre **TailDesk** y usa el asistente de permisos de 1 clic para activar **Grabación de pantalla** y **Accesibilidad**, luego pulsa **Reiniciar TailDesk**.

## 2. Cómo conectarte (2 modos)
- **Modo directo (LAN / Tailscale / IP)**: los equipos en tu misma red aparecen solos en *Resumen* (`LAN · 2 ms`). Haz clic en **Emparejar con código** (código de 6 dígitos) o **Conectar**.
- **Modo servidor propio (ID de 9 dígitos)**: configura tu servidor en *Ajustes → Red* (`Host`, `Clave pública`, botón **Probar conexión**) y conecta con cualquier amigo escribiendo su ID de 9 dígitos.

## 3. Acceso desatendido y seguridad
- Ve a *Ajustes → Seguridad* para activar una contraseña permanente (guardada como hash **Argon2id**, nunca en texto plano, con bloqueo tras 5 intentos fallidos).
- Cambia en cualquier momento entre *Aceptando conexiones*, *Solo acceso desatendido* o *Bloqueado*.

## 4. Funciones principales
- **Cursor y teclado (KVM 125 Hz)**: empuja el ratón fuera del borde elegido para cruzar físicamente al otro ordenador; pulsa `Scroll Lock` o vuelve por el borde opuesto para regresar.
- **Pantalla 60 FPS GPU**: vídeo H.264 acelerado por GPU (WebCodecs), modos de calidad en vivo, multi-monitor, pizarra, capturas PNG y chat cifrado.
- **Portapapeles Universal**: copia en Windows y pega en macOS automáticamente en segundo plano.
- **Archivos 2 paneles y Terminal Remota**: sube/descarga archivos directamente por QUIC y ejecuta comandos PowerShell / zsh remotos.
