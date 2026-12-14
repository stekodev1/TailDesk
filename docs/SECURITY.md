# Modelo de amenazas y seguridad — TailDesk

## 1. Principio fundamental: defensa en profundidad
Aunque Tailscale ya cifra el tráfico con WireGuard, TailDesk **nunca confía ciegamente en la red** (ni en la LAN doméstica ni en la tailnet). Toda sesión aplica autenticación mutua y cifrado TLS 1.3 extremo a extremo sobre QUIC.

## 2. Identidad y pinning (TOFU)
- Cada equipo genera un par de claves **Ed25519** al primer arranque.
- El ID de 9 dígitos se deriva de `SHA-256(pubkey)` solo para identificación visual; la verificación real valida la huella completa (`XXXX-XXXX-XXXX-XXXX`) del certificado X.509 autofirmado.
- **TOFU + Pinning**: la primera conexión muestra la huella para verificación humana y la fija en `TrustStore`. Si cambia, la conexión se bloquea en el handshake TLS y se muestra una alerta roja.

## 3. Autenticación y control de acceso
- **Modo interactivo**: diálogo siempre visible en el host con nombre del equipo remoto, usuario Tailscale, IP, huella y toggles granulares de permisos. Timeout de 30 s → rechazo automático.
- **Acceso desatendido**: la contraseña se almacena localmente como **Argon2id** y se autentica mediante **SPAKE2** (PAKE), garantizando que la contraseña nunca viaja por la red y evitando ataques offline sobre capturas de tráfico.
- **Rate limiting**: tras 5 fallos consecutivos se aplica bloqueo exponencial (`30 s, 60 s, 120 s…`) por `device_id` e IP.
- **Escucha restringida**: `td-discovery::is_allowed_listen_ip` bloquea IPs públicas por defecto, restringiendo la escucha a rangos Tailscale (`100.64.0.0/10`, `fd7a:115c:a1e0::/48`) y LAN privada (`10/8`, `172.16/12`, `192.168/16`, `fe80::/10`, `fc00::/7`).

## 4. Transparencia, auditoría y cadena de suministro
- **Indicador activo** siempre visible en el equipo controlado + botón "Desconectar" en un clic.
- **Auditoría local**: registro JSONL de sesiones; exportador de diagnóstico redacta automáticamente hashes y secretos (`<REDACTED>`).
- **Licencias y vulnerabilidades**: `cargo deny check` en CI verifica todas las dependencias (cero GPL/AGPL, cero vulnerabilidades críticas).
