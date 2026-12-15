# Modelo de Seguridad y Amenazas — TailDesk

## 1. Cifrado y Transporte
- **Señalización**: TLS obligatorio (`WSS`) mediante Caddy 2 en producción.
- **Sesión P2P**: QUIC con **TLS 1.3 obligatorio** e identidades persistentes **Ed25519**.
- **Sin acceso al contenido**: el servidor de señalización y el relay coturn solo ven metadatos de conexión y paquetes cifrados de extremo a extremo.

## 2. Autenticación y Protección Anti Fuerza Bruta
- **Contraseñas nunca en claro**: el acceso desatendido guarda únicamente hashes **Argon2id** en almacenamiento local.
- **Prueba ligada a huellas (`td_crypto::compute_fingerprint_bound_auth`)**: HMAC-SHA256 sobre `nonce || fp_A || fp_B || session_id`, impidiendo que un servidor comprometido altere certificados o SDP (MITM).
- **Código de verificación humano (`td_crypto::compute_verification_code`)**: 6 caracteres derivados de `SHA-256(fp_A || fp_B)`, idénticos en ambos equipos.
- **Rate limiting**: en cliente controlado (bloqueo exponencial tras 5 fallos) y en `taildesk-signal` (30 msg/s, 10 `connect`/min por IP, bloqueo de 10 min tras 5 fallos).

## 3. Aislamiento de Red
- `td_discovery::is_allowed_listen_ip` rechaza automáticamente cualquier IP pública de Internet en modo directo.
- En `coturn`, `denied-peer-ip` bloquea todos los rangos privados RFC1918/CGNAT/loopback/ULA para evitar ataques SSRF a través del relay.
- Escaneo automático de secretos (`gitleaks`) y auditoría de dependencias (`cargo deny`) en GitHub Actions.
