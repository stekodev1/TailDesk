# Checklist de prueba manual — TailDesk

> Para verificar entre dos equipos reales (LAN y Tailscale).

## Preparación
- [ ] Tailscale instalado en ambos equipos, misma tailnet, MagicDNS activo.
- [ ] `tailscale ping <otro-equipo>` → "via direct".
- [ ] TailDesk instalado (versión instalador) en el host y en el visor.

## Conexión básica
- [ ] El equipo remoto aparece solo en "Equipos en tu red".
- [ ] Conectar por ID, por nombre MagicDNS y por IP.
- [ ] Diálogo de aceptación en el host; aceptar → se ve la pantalla en < 1 s (LAN).
- [ ] Primera conexión muestra huella; segunda no la vuelve a pedir.

## Vídeo y control
- [ ] Overlay de métricas: encoder HW correcto (NVENC/QSV/AMF), 60 FPS, RTT razonable.
- [ ] Mover el ratón se siente instantáneo; escribir texto en el Bloc de notas sin retraso perceptible.
- [ ] Ver un vídeo de YouTube en el host: fluido.
- [ ] Cambiar entre "Mejor velocidad / Equilibrado / Mejor calidad" en caliente.
- [ ] Multimonitor: cambiar de monitor y "ver todos".
- [ ] Teclado español: ñ, tildes, @, €, AltGr funcionan.

## Funciones
- [ ] Copiar texto e imagen en ambos sentidos.
- [ ] Copiar archivos con Ctrl+C / Ctrl+V entre equipos.
- [ ] Transferir una carpeta de 5 GB; cortar la red a mitad y reanudar.
- [ ] Audio del host se oye en el visor.
- [ ] Chat.

## Desatendido y sistema (Windows)
- [ ] Definir contraseña de acceso desatendido; conectar sin que nadie acepte.
- [ ] Contraseña incorrecta 5 veces → bloqueo temporal.
- [ ] Abrir algo como administrador en el host → se ve y se controla el diálogo UAC.
- [ ] Bloquear el host (Win+L) → se ve la pantalla de login y se puede escribir la contraseña.
- [ ] Ctrl+Alt+Supr desde la barra.
- [ ] "Reiniciar y reconectar" → vuelve a conectar solo tras el reinicio.

## Diseño
- [ ] Tema oscuro, claro y "sistema" se ven bien en todas las pantallas.
- [ ] Escalado de Windows al 125 % y 150 %: nada borroso ni cortado.
- [ ] Todo se puede usar solo con teclado (Tab, Enter, Esc).
- [ ] La toolbar de sesión aparece al acercar el ratón arriba y se oculta sola.

## Red
- [ ] Probar desde fuera de casa (datos móviles con el portátil) por Tailscale.
- [ ] Forzar DERP (bloquear UDP) → aviso en la UI y sigue funcionando.
