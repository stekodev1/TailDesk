# Protocolo de red de TailDesk (`taildesk/1`)

## 1. Transporte QUIC
- **Protocolo**: QUIC sobre UDP, puerto por defecto `47800` (configurable).
- **ALPN**: `taildesk/1` (sesión) y `taildesk/1-probe` (sonda de descubrimiento / ping).
- **TLS 1.3**: certificado autofirmado X.509 generado a partir de la clave **Ed25519** del equipo. No utiliza CAs; se verifica la huella SHA-256 (`XXXX-XXXX-XXXX-XXXX`) mediante TOFU + pinning.
- **MTU**: `initial_mtu = 1200` (óptimo para Tailscale MTU 1280) con PMTUD hasta `1452` en LAN.
- **Keep-alive**: 1 s · **Idle timeout**: 10 s · **Control de congestión (streams)**: BBR.

## 2. Canales lógicos
| Canal | Tipo QUIC | Prioridad | Framing | Contenido |
|---|---|---|---|---|
| `control` | stream bidi #0 | +100 | u32 BE len + Protobuf `Envelope` | handshake, auth, permisos, monitores, calidad, stats |
| `input` | stream uni visor→host | +100 | u32 BE len + Protobuf `InputEvent` | ratón abs/rel, rueda, teclas scancode/HID |
| `video` | datagramas | alta | cabecera binaria 12 B + payload NAL | fragmentos de fotogramas + FEC |
| `cursor` | datagramas | alta | cabecera binaria 12 B (`type=0x02`) | posición del cursor (≤ 240 Hz) |
| `audio` | datagramas | media | cabecera binaria 12 B (`type=0x03`) | paquetes Opus de 10 ms |
| `clipboard` | stream bidi | +10 | u32 BE len + Protobuf | texto, PNG, rutas de archivos |
| `chat` | stream bidi | 0 | u32 BE len + Protobuf | mensajes de chat |
| `files` | stream bidi por transferencia | -100 | control + chunks | transferencia reanudable con SHA-256 |

## 3. Cabecera binaria de datagrama (12 bytes, big-endian)
```
byte 0:     type (0x01=video, 0x02=cursor, 0x03=audio)
byte 1:     flags (bit0=keyframe, bit1=fec_parity, bit2=intra_refresh_complete, bit3=last_of_frame)
bytes 2..4: frame_id (u16)
bytes 4..6: frag_idx (u16)
bytes 6..8: frag_cnt (u16)
bytes 8..12: capture_ts_us (u32, microsegundos relativos al inicio de sesión)
bytes 12..: payload (<= max_datagram_size - 12)
```

## 4. Handshake y autenticación
1. Visor envía `Hello{version, device_id, device_name, caps}`.
2. Host comprueba `version.major == 1` y responde `HelloAck{version, device_id, device_name, caps, monitors, auth_methods}`.
3. Autenticación:
   - **Interactiva**: `AuthRequest{AUTH_INTERACTIVE}` → diálogo en el host → `AuthResult`.
   - **Desatendida (PAKE)**: `AuthRequest{AUTH_PAKE, spake2_msg}` → `PakeReply{spake2_msg}` → `PakeConfirm{hmac}` → `AuthResult`. Rate limit: 5 fallos → bloqueo exponencial 30 s, 60 s, 120 s…
4. Visor envía `StartStream` y el host comienza a emitir datagramas de vídeo/cursor/audio.
