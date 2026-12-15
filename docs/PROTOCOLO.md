# Protocolo de Señalización y Transporte — TailDesk v1

## 1. Señalización (`taildesk-signal`, JSON sobre WSS en `/ws`)
Todos los mensajes llevan `"v": 1`:
- `hello` (C→S): `{ pubkey, version, platform, name }`
- `challenge` (S→C): `{ nonce }` (32 bytes aleatorios en base64)
- `register` (C→S): `{ sig }` (firma Ed25519 sobre `nonce`)
- `registered` (S→C): `{ id, turn: { urls, username, credential, ttl }, server_time }`
- `ping` / `pong` (C↔S): heartbeat cada 20 s; offline automático a los 65 s.
- `presence_query` (C→S) / `presence` (S→C): consulta hasta 100 IDs.
- `connect` (A→S) / `incoming` (S→B): `{ target_id, session_id, requester, mode }`.
- `relay` (A↔S↔B): `{ session_id, payload }` (opaco, el servidor nunca inspecciona el contenido).
- `session_end` (A/B→S): `{ session_id, reason }`.
- `auth_failed` (B→S): `{ source_id }` (tras 5 fallos en 5 min bloquea 10 min).
- `error` (S→C): `{ code, message, retry_after? }` (`TARGET_OFFLINE`, `TARGET_NOT_FOUND`, `RATE_LIMITED`, `BAD_SIGNATURE`, `VERSION_UNSUPPORTED`, `INTERNAL`).

## 2. Transporte directo P2P (QUIC UDP 47800 + TLS 1.3)
- **Stream #0 (bidireccional)**: autenticación (Argon2id / código 6 dígitos), `MonitorList`, `SetQuality`, `SelectMonitor`, `ChatMessage`, `ClipboardMessage`.
- **Stream #1 (unidireccional cliente→host)**: eventos `InputEvent` (ratón absoluto/relativo, botones, rueda, teclas HID, Unicode `TextInput`, `ReleaseAll`).
- **Stream #2 (unidireccional host→cliente)**: vídeo H.264 Annex-B con cabecera de 9 bytes `[flags: u8][w: u16 BE][h: u16 BE][len: u32 BE]` hacia WebCodecs GPU `VideoDecoder`.
- **Streams #N (bidireccionales bajo demanda)**: gestor de archivos 2 paneles (`ListDir`, `Download`, `Upload`) y terminal remota (`ExecShell`).
- **Descubrimiento LAN**: beacon UDP `47801` cada 2 s + descubrimiento Tailscale.
