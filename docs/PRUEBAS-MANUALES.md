# Pruebas Manuales — TailDesk (Windows ↔ macOS)

Marca cada casilla al probar en tu PC (Windows 11) y tu MacBook (Apple Silicon):

## Conexión y red
- [ ] Descubrimiento automático LAN (`LAN · 2 ms`) en *Resumen* en Windows y macOS
- [ ] Emparejamiento con código de 6 dígitos (Mac → Win y Win → Mac)
- [ ] Prueba de servidor local con `docker compose -f deploy/docker-compose.dev.yml up -d` + botón **Probar conexión** en *Ajustes → Red*

## Vídeo, ratón, teclado y KVM
- [ ] Pantalla remota 60 FPS GPU (Win → Mac y Mac → Win)
- [ ] Cursor nativo visible en macOS, arrastre y doble clic
- [ ] Teclado español (`ñ`, `@`, `á`, `é`, `¿`, `¡`, `€`) y atajos `Cmd`/`Ctrl`
- [ ] KVM de cruce de borde a 125 Hz (*Cursor y teclado*) + retorno con borde opuesto / `Scroll Lock`

## Funciones y seguridad
- [ ] Portapapeles Universal automático + historial sincronizado
- [ ] Gestor de archivos 2 paneles (subir y descargar archivo)
- [ ] Terminal Remota QUIC (`hostname`, `whoami`)
- [ ] Contraseña desatendida Argon2id + bloqueo tras intentos fallidos
- [ ] Tema oscuro/claro + Español/Inglés persistidos al reiniciar
