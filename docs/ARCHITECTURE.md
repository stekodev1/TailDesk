# Arquitectura de TailDesk

> Documento vivo. Se actualiza a medida que avanza cada fase.

## Visión general

TailDesk utiliza un motor propio en **Rust** con transporte **QUIC** (`quinn`) directo sobre LAN o Tailscale, captura y codificación de vídeo acelerada por hardware y una interfaz de escritorio en **Tauri 2 + React**. El vídeo se renderiza en una ventana nativa (`winit` + `wgpu`) sin pasar por la webview.

```
[Equipo Host]                                         [Equipo Visor]
td-service (SYSTEM) <--IPC--> td-agent (sesión)       td-client + td-render (wgpu)
      │                                                     ▲
      └────────────── QUIC/UDP :47800 (LAN / Tailscale) ────┘
                                                            │
                                                      apps/desktop (Tauri 2)
```

## Mapa de crates

| Crate | Responsabilidad |
|---|---|
| `td-common` | Configuración TOML, constantes de marca, rutas por SO, errores y logging rotativo |
| `td-proto` | Definición y código generado Protobuf (`proto/taildesk.proto`) |
| `td-crypto` | Identidad Ed25519, almacén seguro por SO, ID de 9 dígitos, TOFU pinning, SPAKE2 + Argon2id |
| `td-transport` | Servidor/cliente QUIC (`quinn`), canales priorizados, fragmentación de datagramas y FEC |
| `td-capture` | Trait `ScreenCapturer` e implementaciones DXGI / WGC / GDI / X11 / Wayland / ScreenCaptureKit |
| `td-codec` | Traits `VideoEncoder`/`VideoDecoder`, autodetección HW, NVENC, QSV, AMF, VT, VAAPI, openh264 |
| `td-input` | Captura e inyección de ratón/teclado y tabla de mapeo USB HID multiplataforma |
| `td-audio` | Captura loopback, codificación/decodificación Opus 10 ms y reproducción |
| `td-clipboard` | Sincronización bidireccional de texto, imágenes y archivos |
| `td-files` | Transferencia de archivos reanudable con verificación hash y cola |
| `td-discovery` | Tailscale LocalAPI, mDNS `_taildesk._udp.local` y selección happy eyeballs |
| `td-rate` | Control de bitrate adaptativo (GCC simplificado) y FEC adaptativo |
| `td-host` | Orquestador de sesión del lado host |
| `td-client` | Orquestador de sesión del lado visor |
| `td-render` | Ventana nativa `winit` + `wgpu`, shader NV12/P010→RGB y overlay de métricas |
| `td-ipc` | Comunicación IPC entre `td-service`, `td-agent` y la UI Tauri |
| `td-recorder` | Grabación y reproducción `.tdrec` |
| `td-testkit` | Fuente de vídeo sintética, inyector simulado y utilidades de test |
