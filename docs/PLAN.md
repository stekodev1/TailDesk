# TailDesk — Plan maestro para Google Antigravity

> Escritorio remoto tipo AnyDesk, **solo para red local (LAN) y Tailscale**, sin servidores de terceros, pensado para la **mínima latencia posible** estés donde estés.
>
> Nombre provisional del proyecto: **TailDesk** (se puede cambiar en un único sitio: `crates/td-common/src/brand.rs` + `apps/desktop/src-tauri/tauri.conf.json`).
>
> Este documento es la **única fuente de verdad**. El agente debe leerlo entero antes de escribir una línea de código. Guárdalo en el proyecto como `docs/PLAN.md`.

---

## ÍNDICE

0. [Puesta en marcha en Antigravity](#0-puesta-en-marcha-en-antigravity)
1. [Reglas de trabajo del agente (OBLIGATORIAS)](#1-reglas-de-trabajo-del-agente-obligatorias)
2. [Protocolo de progreso (%)](#2-protocolo-de-progreso-)
3. [Qué es "idéntico a AnyDesk" aquí: alcance funcional](#3-alcance-funcional-paridad-con-anydesk)
4. [Las opciones posibles y la elegida](#4-opciones-posibles-y-decisión)
5. [Arquitectura general](#5-arquitectura-general)
6. [Stack tecnológico exacto](#6-stack-tecnológico-exacto)
7. [Estructura del repositorio](#7-estructura-del-repositorio)
8. [Protocolo de red (cable)](#8-protocolo-de-red)
9. [Pipeline de vídeo de baja latencia](#9-pipeline-de-vídeo-de-baja-latencia)
10. [Entrada (ratón/teclado)](#10-entrada-ratónteclado)
11. [Seguridad](#11-seguridad)
12. [Tailscale y LAN: descubrimiento y conexión](#12-tailscale-y-lan)
13. [Diseño completo (UI/UX + sistema de diseño)](#13-diseño-completo-uiux--sistema-de-diseño)
14. [Fases y tareas con pesos de %](#14-fases-y-tareas-con-pesos)
15. [Objetivos de rendimiento](#15-objetivos-de-rendimiento)
16. [Testing y CI](#16-testing-y-ci)
17. [Empaquetado e instalación](#17-empaquetado-e-instalación)
18. [Entorno de Antigravity: qué se puede probar y qué no](#18-entorno-de-antigravity-qué-se-puede-probar-y-qué-no)
19. [Checklist de prueba manual (para el usuario)](#19-checklist-de-prueba-manual)
20. [Plantilla del resumen final](#20-plantilla-del-resumen-final)
21. [Glosario rápido](#21-glosario)

---

## 0. Puesta en marcha en Antigravity

> Antigravity trabaja **en tu propio PC con Windows**, con tu GPU, tu Tailscale y tu escritorio real. Eso es una gran ventaja frente a un agente en la nube: puede compilar, ejecutar y medir de verdad (NVENC/QuickSync/AMF, captura DXGI, entrada real).

### 0.1 Requisitos previos (instálalos tú una vez, o deja que el agente lo haga en la Fase 0)

Abre **PowerShell** y ejecuta (si algo ya lo tienes, winget lo salta):

```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id OpenJS.NodeJS.LTS -e
winget install --id LLVM.LLVM -e
winget install --id Google.Protobuf -e
winget install --id Casey.Just -e
winget install --id Tailscale.Tailscale -e
npm install -g pnpm
rustup default stable
```

Después **cierra y vuelve a abrir** Antigravity para que coja el PATH nuevo.

FFmpeg con librerías de desarrollo (headers + .lib) lo descarga y configura el agente en la tarea 0.7 (build "shared" de FFmpeg 7.x en `third_party/ffmpeg`, variable `FFMPEG_DIR`).

### 0.2 Crear el proyecto

1. Crea la carpeta `C:\Projects\taildesk` (o la ruta que prefieras).
2. En Antigravity: **Open Folder / Open Workspace** → esa carpeta.
3. Crea `docs\PLAN.md` y pega dentro **este archivo entero**.
4. Crea los archivos de la sección 0.3 y 0.4 (o pídele al agente en el primer mensaje que los cree copiándolos tal cual de `docs/PLAN.md`; el prompt de 0.6 ya lo hace).

### 0.3 `AGENTS.md` (en la raíz del proyecto — Antigravity lo carga siempre como regla)

````markdown
# TailDesk — Reglas del agente

Fuente de verdad: `docs/PLAN.md`. Léelo entero al empezar cada conversación.
Estado actual: `PROGRESS.md`. Decisiones: `DECISIONS.md`.

## Autonomía
- No hagas preguntas al usuario. Ante una duda, decide según docs/PLAN.md, apúntalo en DECISIONS.md y sigue.
- No pares hasta que todas las tareas de la sección 14 del plan estén completadas y verificadas.
- Si algo falla, prueba al menos 3 enfoques distintos antes de marcarlo como bloqueado; si se bloquea, documéntalo en PROGRESS.md y continúa con la siguiente tarea.
- Única excepción: acciones que necesitan al usuario físicamente (UAC con contraseña de admin, segundo PC, conceder permisos del sistema). Prepara un script o instrucciones, márcalo "⚠ acción del usuario" en PROGRESS.md y sigue con otra cosa.

## Progreso (obligatorio)
- Al empezar y al terminar cada tarea, y tras cada paso significativo, escribe en el chat una línea con el formato de la sección 2 del plan: `[PROGRESO 37.5%] ███████░░░ Fase 3 · Tarea 3.5 — ...`
- Mantén actualizados PROGRESS.md y la lista de tareas (Task) de Antigravity con el mismo %.

## Calidad
- Antes de dar una tarea por hecha: `cargo fmt --all`, `cargo clippy --workspace -- -D warnings`, `cargo nextest run --workspace` (o `cargo test`), `pnpm -C apps/desktop lint` y `typecheck`.
- Commits pequeños con Conventional Commits. Una rama por fase, merge a main al cerrarla.
- Nunca copies código de RustDesk, AnyDesk ni de proyectos GPL/AGPL. Dependencias solo MIT/Apache/BSD/ISC/Zlib/MPL (cargo deny).
- Diseño: la sección 13 del plan es obligatoria. Solo colores y medidas de los tokens.
- Nunca secretos en el repo.

## Entorno
- SO: Windows 11, PowerShell. Usa rutas Windows y comandos PowerShell.
- No ejecutes nada que desinstale software, formatee, borre fuera del proyecto o cambie ajustes del sistema sin que esté en el plan.
- Procesos largos (servidores dev, host de pruebas): arráncalos en segundo plano y páralos al terminar.
````

### 0.4 Workflows (comandos con barra) en `.agents/workflows/`

Cada archivo se invoca escribiendo `/nombre` en el chat del agente.

**`.agents/workflows/continuar.md`**
````markdown
---
description: Retomar el proyecto TailDesk donde se quedó
---
1. Lee AGENTS.md, docs/PLAN.md (secciones 1, 2, 14 y la de la fase actual) y PROGRESS.md.
2. Calcula el % global actual con las reglas de la sección 2.3 y escríbelo con el formato de progreso.
3. Identifica la siguiente tarea pendiente de la sección 14 (la primera no completada de la fase en curso).
4. Crea/actualiza la lista de tareas de Antigravity con las tareas restantes de la fase.
5. Trabaja tarea por tarea sin preguntar, informando del progreso en cada cambio de tarea, hasta terminar la fase.
6. Al terminar la fase ejecuta el workflow /verificar y luego sigue con la siguiente fase sin parar.
````

**`.agents/workflows/progreso.md`**
````markdown
---
description: Mostrar el progreso actual del proyecto
---
1. Lee PROGRESS.md y la sección 14 de docs/PLAN.md.
2. Recalcula el % global (sección 2.3).
3. Responde con el formato de la sección 2.2: barra, fase, tarea actual, último hecho, siguiente, incidencias y la lista "⚠ verificar / acción del usuario".
````

**`.agents/workflows/verificar.md`**
````markdown
---
description: Verificar calidad antes de cerrar una tarea o fase
---
// turbo
1. cargo fmt --all -- --check
// turbo
2. cargo clippy --workspace --all-targets -- -D warnings
// turbo
3. cargo nextest run --workspace
// turbo
4. pnpm -C apps/desktop lint
// turbo
5. pnpm -C apps/desktop typecheck
// turbo
6. cargo deny check
7. Revisa los criterios de aceptación (CA) de las tareas de la fase en docs/PLAN.md y comprueba cada uno.
8. Si algo falla, arréglalo y repite. Cuando todo pase, actualiza PROGRESS.md y haz commit + merge de la rama de fase.
````

**`.agents/workflows/resumen-final.md`**
````markdown
---
description: Generar el resumen final del proyecto
---
1. Comprueba que todas las tareas de la sección 14 están completadas o marcadas ⚠ con motivo.
2. Ejecuta /verificar.
3. Recoge estadísticas (git log --oneline | measure, líneas de Rust y TS, nº de tests, cobertura).
4. Escribe docs/RESUMEN_FINAL.md y responde en el chat con la plantilla exacta de la sección 20 del plan.
````

### 0.5 Ajustes recomendados de Antigravity para que no pare

En los ajustes del agente (los nombres exactos pueden variar según la versión):
- **Modo**: *Planning* (planifica y genera plan de implementación + lista de tareas antes de actuar). Para tareas pequeñas puede usar *Fast*.
- **Ejecución de comandos de terminal**: la opción más autónoma (tipo *Always proceed* / *Turbo*). Si prefieres algo de control, deja *Agent decides* y añade a la lista de permitidos: `cargo`, `rustup`, `pnpm`, `npm`, `node`, `git`, `just`, `protoc`, `winget`.
- **Revisión de artefactos** (plan de implementación, etc.): la opción en la que el agente **sigue sin esperar tu aprobación** (tipo *Always proceed* / *Agent decides*).
- **Navegador del agente**: permitido para `localhost` (lo usará para probar la UI en `http://localhost:1420`).
- Modelo: el que elijas (p. ej. el que usas habitualmente). Para fases pesadas (3, 7, 8) usa el modo de razonamiento más alto disponible.

> Aviso honesto: ponerlo en modo totalmente autónomo significa que ejecutará comandos en tu PC sin preguntarte. Las reglas de `AGENTS.md` le prohíben tocar nada fuera del proyecto, pero conviene trabajar en una carpeta dedicada y con Git.

### 0.6 Prompt inicial para pegar en el chat del agente

```
Lee docs/PLAN.md entero: es la especificación completa y la única fuente de verdad del proyecto TailDesk.

1. Si no existen, crea AGENTS.md y los 4 workflows de .agents/workflows/ copiándolos EXACTAMENTE de la sección 0.3 y 0.4 del plan.
2. Trabaja 100% autónomo: NO me hagas preguntas. Si dudas, decide, apúntalo en DECISIONS.md y sigue.
3. Informa del progreso con el formato de la sección 2 al empezar y terminar cada tarea y tras cada paso importante; mantén PROGRESS.md y tu lista de tareas al día.
4. No pares hasta completar todas las tareas de la sección 14 con sus criterios de aceptación. Lo que necesite al usuario físicamente márcalo "⚠ acción del usuario" y sigue con otra cosa.
5. El diseño de la sección 13 es obligatorio.
6. Al terminar ejecuta /resumen-final.

Empieza ya por la Fase 0.
```

### 0.7 Si la conversación se hace muy larga

Este proyecto es grande y el contexto del agente se llenará. Cuando notes que va lento o "olvida" cosas:
1. Abre una **conversación nueva** en el mismo workspace.
2. Escribe solo: `/continuar`
El agente retoma leyendo `PROGRESS.md`, sin perder nada. Recomendado: **una conversación por fase**.

---

## 1. Reglas de trabajo del agente (OBLIGATORIAS)

1. **Cero preguntas.** Nunca pidas confirmación al usuario. Ante ambigüedad: decide, registra en `DECISIONS.md` (formato abajo) y continúa.
2. **No parar hasta el 100 %.** El trabajo solo termina cuando la sección 14 está completa y verificada. Un fallo no es motivo para detenerse: es motivo para cambiar de enfoque.
3. **Orden:** seguir las fases en orden. Dentro de una fase, se pueden paralelizar tareas independientes.
4. **Commits pequeños y frecuentes** con Conventional Commits (`feat(capture): ...`, `fix(transport): ...`). Una rama por fase (`phase/03-codec`), merge a `main` al cerrar la fase con CI en verde.
5. **Nunca copiar código de RustDesk, AnyDesk ni de ningún proyecto con licencia incompatible.** Se pueden **estudiar** como referencia (RustDesk es AGPL-3.0, Sunshine es GPL-3.0). Todo el código de TailDesk es propio. Dependencias permitidas: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0. Controlado con `cargo deny`.
6. **No usar la marca, el logo ni los textos de AnyDesk.** Se replica la *funcionalidad* y la *experiencia de uso*, con identidad visual propia.
7. **Calidad:** `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`, `pnpm lint`, `pnpm typecheck` deben pasar antes de cada merge.
8. **Documentación viva:** `README.md`, `docs/ARCHITECTURE.md`, `docs/PROTOCOL.md`, `PROGRESS.md`, `DECISIONS.md`, `CHANGELOG.md` siempre actualizados.
9. **Sin secretos en el repo.** Nada de claves, tokens ni contraseñas commiteadas.
10. **Se trabaja en el PC Windows real del usuario**: probar de verdad todo lo posible (GPU, captura, entrada, Tailscale). Lo que necesite segundo equipo, permisos de administrador o una persona delante se prepara (scripts + instrucciones) y se marca `⚠ acción del usuario` en `PROGRESS.md` (ver sección 18). Eso **no** cuenta como bloqueo.
11. **Entorno Windows**: PowerShell, rutas Windows, toolchain MSVC. Procesos de prueba en segundo plano y parados al terminar.
12. **Contexto largo**: una conversación por fase; para retomar en una nueva, usar `/continuar` (sección 0.7).

### Formato de `DECISIONS.md`

```
## D-012 — Codec por defecto en LAN
- Fecha: 2026-12-10 17:42
- Contexto: el plan permite H.264 o HEVC por defecto.
- Opciones: (a) H.264 (b) HEVC (c) AV1
- Decisión: (a) H.264, HEVC si ambos extremos lo soportan por HW.
- Motivo: compatibilidad universal de decodificación HW.
- Reversible: sí (setting `video.preferred_codec`).
```

---

## 2. Protocolo de progreso (%)

### 2.1 Cuándo informar

El agente escribe una línea de progreso en el chat:

- **Al empezar y al terminar cada tarea** (ID tipo `3.2`).
- **Tras cada paso significativo** dentro de una tarea (compilar, pasar tests, terminar un archivo importante). En la práctica, cada pocos minutos como máximo.
- **Cuando cambia de enfoque** porque algo ha fallado.
- **Cuando termina una fase.**

Además mantiene la **lista de tareas (Task) de Antigravity** y `PROGRESS.md` con el mismo %. Así, aunque no estés mirando el chat, al abrir el panel del agente ves exactamente por dónde va. En cualquier momento puedes escribir `/progreso`.

> Nota: los agentes no tienen un reloj que los despierte cada minuto; el progreso se informa en cada paso de trabajo, que suele ser más frecuente que eso.

### 2.2 Formato exacto del mensaje

```
[PROGRESO 37.5%] ███████░░░░░░░░░░░░░
Fase 3 · Códec y render (15%) → 4/9 tareas
Tarea actual: 3.5 Decodificación HW en el visor (D3D11VA)
Hecho ahora: encoder NVENC con intra-refresh funcionando en test sintético
Siguiente: render wgpu de texturas NV12
Incidencias: ninguna
```

Heartbeat corto (cuando no hay cambio de tarea):

```
[PROGRESO 37.8%] 3.5 · compilando y pasando tests de decode (2/5 en verde)
```

### 2.3 Cómo se calcula el %

- Cada fase tiene un **peso** (sección 14). La suma de todos los pesos es **100 %**.
- Cada tarea tiene un **peso dentro de su fase** (la suma de tareas de una fase = 100 % de esa fase).
- `% global = Σ (peso_fase × Σ(peso_tarea_completada) / 100)`
- Una tarea en curso puede sumar parcialmente según sus subtareas marcadas (máximo 90 % de su peso hasta que pasen sus criterios de aceptación).
- El agente mantiene la tabla en `PROGRESS.md` y la barra se genera con 20 bloques (`█` por cada 5 %).

### 2.4 `PROGRESS.md` (plantilla)

```
# Progreso TailDesk — 37.5%

| Fase | Peso | Estado | % fase |
|------|------|--------|--------|
| 0 Bootstrap | 3 | ✅ | 100 |
| 1 Transporte y auth | 10 | ✅ | 100 |
| 2 Captura | 10 | ✅ | 100 |
| 3 Códec y render | 15 | 🔄 | 44 |
| ... | | | |

## Registro
- 17:42 — 3.4 completada (encoder NVENC)
- 17:43 — 3.5 iniciada
## ⚠ Verificar en hardware real
- 7.3 Escritorio seguro UAC (requiere Windows físico)
```

---

## 3. Alcance funcional (paridad con AnyDesk)

Se replica **todo lo que tiene sentido sin servidor central**. Lo que en AnyDesk depende de sus servidores (ID global, relay, cuentas en la nube) se sustituye por Tailscale + LAN.

| Función AnyDesk | TailDesk | Prioridad |
|---|---|---|
| ID numérico del equipo | ID de 9 dígitos derivado de la clave pública + nombre de host / nombre MagicDNS / IP | P0 |
| Conectar escribiendo el ID | Escribir ID, nombre MagicDNS, IP de Tailscale o IP LAN | P0 |
| Ventana "Aceptar / Rechazar" con permisos | Igual, con toggles de permisos por sesión | P0 |
| Acceso desatendido con contraseña | Igual, con PAKE (la contraseña nunca viaja) | P0 |
| Libreta de direcciones | Igual + equipos descubiertos automáticamente (Tailscale/mDNS) | P0 |
| Equipos recientes / favoritos | Igual | P0 |
| Ver y controlar | Igual | P0 |
| Solo ver (view-only) | Igual | P0 |
| Multimonitor (cambiar / ver todos) | Igual | P0 |
| Portapapeles sincronizado (texto, imágenes) | Igual | P0 |
| Copiar/pegar archivos por portapapeles | Igual | P1 |
| Transferencia de archivos (gestor 2 paneles) | Igual | P0 |
| Arrastrar y soltar archivos | Igual | P1 |
| Modos de calidad: Mejor calidad / Equilibrado / Mejor velocidad | Igual + "Personalizado" | P0 |
| Transmisión de audio | Igual (Opus) | P1 |
| Chat | Igual | P1 |
| Pestañas con varias sesiones | Igual | P1 |
| Ctrl+Alt+Supr | Igual (vía servicio en Windows) | P0 |
| Pantalla de login y UAC | Igual (servicio SYSTEM en Windows) | P0 |
| Reiniciar equipo remoto y reconectar | Igual | P1 |
| Grabación de sesión | Igual (archivo `.tdrec`, reproductor integrado) | P2 |
| Modo privacidad (pantalla remota en negro) | Igual en Windows (opcional, experimental) | P2 |
| Pizarra / dibujar en pantalla | Igual (overlay) | P2 |
| Wake-on-LAN | Igual (LAN directo o a través de un nodo Tailscale) | P2 |
| Indicador de calidad de conexión | Igual + overlay de métricas (FPS, RTT, pérdida, bitrate) | P0 |
| Registro de sesiones (auditoría) | Igual, local | P1 |
| Personalización (alias, avatar del equipo) | Igual | P2 |
| Impresión remota | **Fuera de alcance v1** | — |
| Relay en la nube / cuentas | **Fuera de alcance** (lo hace Tailscale) | — |

Plataformas:

| Plataforma | Host (ser controlado) | Visor (controlar) | Fase |
|---|---|---|---|
| Windows 10/11 x64 | ✅ P0 | ✅ P0 | MVP |
| Linux (X11 y Wayland) | ✅ P1 | ✅ P1 | tras MVP |
| macOS 13+ (Apple Silicon e Intel) | ✅ P1 | ✅ P1 | tras MVP |
| Android | ❌ v1 | ✅ P2 (visor) | opcional |

---

## 4. Opciones posibles y decisión

### Opción A — No programar: Sunshine + Moonlight sobre Tailscale
- Latencia bajísima (pensado para gaming), gratis.
- ❌ No es un "AnyDesk": sin transferencia de archivos, sin libreta de direcciones, sin acceso desatendido a la pantalla de login de forma limpia, sin portapapeles de archivos.
- **Útil como referencia de rendimiento** (objetivo a igualar).

### Opción B — Hacer fork de RustDesk y quitarle los servidores
- Rápido de arrancar, muy completo.
- ❌ Licencia AGPL-3.0 (obliga a publicar el código), base de código enorme y ajena, arrastra la arquitectura de relay/rendezvous que no queremos, latencia mejorable.
- **Descartada** para un proyecto propio.

### Opción C — WebRTC (webrtc-rs o libwebrtc)
- Congestión, jitter buffer y FEC ya resueltos.
- ❌ Pesado, señalización innecesaria (ya estamos en la misma red), ICE/STUN/TURN sobra con Tailscale, más difícil de afinar para mínima latencia, libwebrtc es un monstruo de compilar.

### Opción D (ELEGIDA) — Motor propio en Rust + QUIC + códecs por hardware + UI Tauri
- **Rust**: rendimiento nativo, sin GC (sin pausas), seguridad de memoria, gran ecosistema (`quinn`, `windows`, `wgpu`).
- **QUIC (quinn)** directo sobre la IP de Tailscale o LAN: streams fiables para control/archivos y **datagramas no fiables para vídeo** (lo que necesitas para baja latencia: un fotograma perdido no bloquea los siguientes).
- **Captura y codificación en GPU con cero copias** (DXGI → NVENC/QSV/AMF), la misma técnica que usa Sunshine.
- **Tauri 2 + React**: UI moderna y ligera (no es Electron), el vídeo NO pasa por la webview: se dibuja con `wgpu` en una ventana nativa.
- Sin servidores: Tailscale ya da cifrado WireGuard, NAT traversal y conexión P2P directa.

**Decisión final: Opción D.** El resto del documento la desarrolla.

---

## 5. Arquitectura general

```
┌──────────────────────────── EQUIPO HOST (controlado) ─────────────────────────────┐
│                                                                                   │
│  ┌────────────────────┐   IPC (named pipe / UDS, protobuf)   ┌──────────────────┐ │
│  │ td-service         │◄────────────────────────────────────►│ td-agent         │ │
│  │ (Windows: SYSTEM)  │                                      │ (sesión usuario  │ │
│  │ - arranca agentes  │                                      │  o winlogon)     │ │
│  │ - SendSAS (C+A+S)  │                                      │ - captura        │ │
│  │ - escucha QUIC     │                                      │ - encode GPU     │ │
│  │ - auth/permisos    │                                      │ - input inject   │ │
│  └────────┬───────────┘                                      │ - audio, clip    │ │
│           │                                                  └──────────────────┘ │
│           │ QUIC/UDP :47800 (solo interfaces tailscale0 + LAN privada)            │
└───────────┼───────────────────────────────────────────────────────────────────────┘
            │   WireGuard (Tailscale, P2P directo o DERP)  ó  LAN directa
┌───────────┼──────────────────────── EQUIPO VISOR (controla) ──────────────────────┐
│           ▼                                                                       │
│  ┌────────────────────┐        ┌───────────────────────────┐                      │
│  │ td-client (núcleo) │───────►│ Ventana de sesión nativa  │  wgpu: decode HW →   │
│  │ - QUIC             │        │ (winit + wgpu)            │  textura → pantalla  │
│  │ - decode HW        │        └───────────────────────────┘                      │
│  │ - captura input    │        ┌───────────────────────────┐                      │
│  └────────────────────┘◄──────►│ App Tauri (React)         │  libreta, ajustes,   │
│                                │ - UI principal estilo AD  │  archivos, chat      │
│                                └───────────────────────────┘                      │
└───────────────────────────────────────────────────────────────────────────────────┘
```

Puntos clave:

- **Un solo instalador / un solo programa** que sirve como host y como visor (como AnyDesk).
- En Windows, el **servicio** (`td-service`, cuenta SYSTEM) es quien escucha la red y lanza un **agente** (`td-agent`) en la sesión correcta: la del usuario o el escritorio seguro `winsta0\winlogon` (pantalla de login, UAC). Así se puede controlar la pantalla de bloqueo y los diálogos de UAC, igual que AnyDesk.
- En modo **portable** (sin instalar) no hay servicio: el agente corre como el usuario y no puede tocar UAC/login (igual que AnyDesk portable). Se avisa en la UI.
- El **vídeo nunca pasa por la webview**: ventana nativa con `winit` + `wgpu`. La UI Tauri solo hace el "chrome" (barra de herramientas como overlay o ventana hija).

---

## 6. Stack tecnológico exacto

> Usar siempre la **última versión estable** de cada crate/paquete en el momento de empezar, y fijarla en `Cargo.lock` / `pnpm-lock.yaml`. Registrar versiones en `DECISIONS.md`.

### Núcleo (Rust, edición 2021 o superior, toolchain estable)
| Área | Crates / librerías |
|---|---|
| Async | `tokio` (multi-thread), `tokio-util` |
| Transporte | `quinn` (QUIC), `rustls`, `rcgen` (certificados autofirmados) |
| Serialización | `prost` + `prost-build` (protobuf) |
| Criptografía | `ed25519-dalek` (identidad), `spake2` (PAKE para contraseña), `argon2` (hash local), `sha2`, `rand` |
| Windows API | `windows` (crate oficial de Microsoft): DXGI, D3D11, WGC, SendInput, WASAPI, WTS, servicios |
| macOS | `screencapturekit` / `objc2` + `core-graphics`, VideoToolbox vía `ffmpeg` |
| Linux | `ashpd` (xdg-desktop-portal), `pipewire`, `x11rb` (XShm/XTest/XFixes), `evdev`/uinput, `reis` (libei) si disponible |
| Códec | `ffmpeg-next` (FFmpeg 7.x enlazado con NVENC/QSV/AMF/VAAPI/VideoToolbox) + **acceso directo a NVENC** (`nvidia-video-codec-sdk` bindings) para la ruta cero-copia; fallback software `openh264` |
| Audio | `cpal` (+ WASAPI loopback directo en Windows), `opus` (`audiopus`) |
| Render visor | `winit`, `wgpu` (shaders NV12/P010 → RGB) |
| Portapapeles | `arboard` + implementación nativa para archivos (CF_HDROP / NSPasteboard / text/uri-list) |
| Descubrimiento | `mdns-sd` (LAN), cliente propio de la LocalAPI de Tailscale |
| FEC | `reed-solomon-erasure` |
| Logs/métricas | `tracing`, `tracing-subscriber`, `tracing-appender` |
| Config | `serde`, `toml`, `directories` |
| Errores | `thiserror` (libs), `anyhow` (binarios) |
| Tests | `proptest`, `criterion` (benchmarks), `insta` (snapshots) |

### UI de escritorio
- **Tauri 2** (Rust backend) + **React 18/19 + TypeScript + Vite**
- **Tailwind CSS** + **shadcn/ui** (Radix) para componentes
- **Zustand** (estado), **TanStack Query** (llamadas al backend Tauri), **i18next** (ES por defecto + EN)
- `lucide-react` para iconos
- Gestor de paquetes: **pnpm**

### Herramientas
- `cargo-deny`, `cargo-nextest`, `cargo-llvm-cov`
- GitHub Actions con runners `windows-latest`, `ubuntu-latest`, `macos-latest`
- `just` como task runner (`justfile` con `just dev`, `just test`, `just bundle`)

---

## 7. Estructura del repositorio

```
taildesk/
├── Cargo.toml                    # workspace
├── justfile
├── deny.toml
├── rust-toolchain.toml
├── README.md
├── PROGRESS.md
├── DECISIONS.md
├── CHANGELOG.md
├── docs/
│   ├── ARCHITECTURE.md
│   ├── PROTOCOL.md
│   ├── SECURITY.md
│   ├── TAILSCALE.md              # guía de configuración óptima de Tailscale
│   ├── LATENCY.md                # metodología y resultados de medición
│   └── MANUAL_TEST.md            # checklist sección 19
├── proto/
│   └── taildesk.proto
├── crates/
│   ├── td-common/                # config, brand, errores, tipos, logging
│   ├── td-proto/                 # código generado protobuf + helpers
│   ├── td-crypto/                # identidad Ed25519, PAKE, pinning TOFU
│   ├── td-transport/             # QUIC (quinn), streams, datagramas, FEC, fragmentación
│   ├── td-capture/               # trait ScreenCapturer + impls win/mac/linux
│   ├── td-codec/                 # trait Encoder/Decoder + NVENC/QSV/AMF/VT/VAAPI/openh264
│   ├── td-input/                 # trait InputInjector + impls por SO, mapa de teclas
│   ├── td-audio/                 # captura loopback + Opus + reproducción
│   ├── td-clipboard/             # sync de texto/imagen/archivos
│   ├── td-files/                 # transferencia de archivos (reanudable)
│   ├── td-discovery/             # mDNS + Tailscale LocalAPI
│   ├── td-rate/                  # control de congestión / bitrate adaptativo
│   ├── td-host/                  # lógica de sesión del lado host
│   ├── td-client/                # lógica de sesión del lado visor
│   ├── td-render/                # winit + wgpu ventana de sesión
│   ├── td-ipc/                   # IPC servicio ↔ agente ↔ UI
│   ├── td-recorder/              # grabación y reproducción de sesiones
│   └── td-testkit/               # utilidades de test, fuente sintética de vídeo
├── bins/
│   ├── td-service/               # servicio Windows / daemon systemd / launchd
│   ├── td-agent/                 # agente en sesión de usuario
│   └── td-cli/                   # CLI de depuración (td-cli connect, bench, ping)
└── apps/
    └── desktop/
        ├── package.json
        ├── src/                  # React
        │   ├── routes/           # Home, Session, AddressBook, Settings, Files, About
        │   ├── components/
        │   ├── stores/
        │   ├── i18n/
        │   └── lib/tauri.ts      # wrappers tipados de comandos Tauri
        └── src-tauri/
            ├── tauri.conf.json
            └── src/              # comandos Tauri → td-client / td-ipc
```

---

## 8. Protocolo de red

### 8.1 Transporte
- **QUIC sobre UDP**, puerto por defecto **47800** (configurable).
- TLS 1.3 con **certificado autofirmado** generado en el primer arranque a partir de la identidad del equipo. La verificación NO usa CAs: se valida la **huella Ed25519** contra la tabla de equipos de confianza (TOFU, ver sección 11).
- ALPN: `taildesk/1`.
- **MTU**: la interfaz de Tailscale tiene MTU **1280**. Configurar quinn con `initial_mtu = 1200`, activar PMTUD con techo `1452` para LAN. El tamaño máximo de datagrama de vídeo se calcula dinámicamente con `connection.max_datagram_size()`.
- Keep-alive cada 1 s, idle timeout 10 s (reconexión automática transparente si se cae).
- Control de congestión de quinn: **BBR** para streams fiables. El vídeo por datagramas usa el controlador propio `td-rate` (sección 9.6).

### 8.2 Canales lógicos

| Canal | Tipo QUIC | Prioridad | Contenido |
|---|---|---|---|
| `control` | stream bidireccional #0 | máxima | handshake, auth, permisos, cambios de monitor, peticiones de keyframe, estadísticas |
| `input` | stream unidireccional visor→host | máxima | eventos de ratón y teclado (ordenados, fiables) |
| `video` | **datagramas** | alta | fragmentos de fotogramas codificados |
| `cursor` | datagramas | alta | posición del cursor (la forma va por `control`) |
| `audio` | datagramas | media | paquetes Opus de 10 ms |
| `clipboard` | stream bidireccional | media | contenido de portapapeles |
| `files` | un stream por transferencia | baja | chunks de archivos |
| `chat` | stream bidireccional | baja | mensajes |

Usar `quinn::SendStream::set_priority` para que archivos nunca retrasen input/control.

### 8.3 Handshake

```
Visor                                         Host
  │──── QUIC + TLS (certs autofirmados) ───────►│
  │  verifica huella del host (TOFU/pinned)     │  verifica huella del visor
  │──── Hello{version, device_id, name,        ►│
  │          caps{codecs, hw, max_res, audio}}  │
  │◄─── HelloAck{version, device_id, name,      │
  │          caps, monitors[], auth_methods[]}  │
  │                                             │
  │  Modo A: interactivo                        │
  │──── AuthRequest{method=INTERACTIVE} ───────►│ → diálogo "Aceptar/Rechazar"
  │◄─── AuthResult{ok, granted_permissions}     │
  │                                             │
  │  Modo B: desatendido (contraseña)           │
  │──── AuthRequest{method=PAKE, spake2_msg} ──►│
  │◄─── PakeReply{spake2_msg}                   │
  │──── PakeConfirm{hmac} ─────────────────────►│
  │◄─── AuthResult{ok, granted_permissions}     │
  │                                             │
  │──── StartStream{monitor, quality, codec} ──►│
  │◄═══ video/cursor/audio datagramas ══════════│
```

- Versionado: `major.minor`. Incompatibilidad de `major` → error claro en la UI.
- Rate-limit de intentos de contraseña: 5 fallos → bloqueo exponencial (30 s, 60 s, 120 s…) por device_id e IP.

### 8.4 Mensajes (extracto de `proto/taildesk.proto`)

```protobuf
syntax = "proto3";
package taildesk.v1;

message Envelope { oneof msg {
  Hello hello = 1; HelloAck hello_ack = 2; AuthRequest auth_request = 3;
  PakeReply pake_reply = 4; PakeConfirm pake_confirm = 5; AuthResult auth_result = 6;
  StartStream start_stream = 7; StopStream stop_stream = 8;
  RequestKeyframe request_keyframe = 9; ReceiverReport receiver_report = 10;
  SetQuality set_quality = 11; SelectMonitor select_monitor = 12;
  MonitorList monitor_list = 13; CursorShape cursor_shape = 14;
  PermissionUpdate permission_update = 15; SpecialAction special_action = 16;
  ChatMessage chat = 17; SessionEnd session_end = 18;
}}

message Caps {
  repeated Codec decoders = 1; repeated Codec encoders = 2;
  bool hw_decode = 3; bool hw_encode = 4; bool yuv444 = 5;
  uint32 max_width = 6; uint32 max_height = 7; uint32 max_fps = 8;
  bool audio = 9; bool file_clipboard = 10;
}
enum Codec { CODEC_UNSPECIFIED = 0; H264 = 1; HEVC = 2; AV1 = 3; }

message Monitor { uint32 id = 1; string name = 2; int32 x = 3; int32 y = 4;
  uint32 width = 5; uint32 height = 6; float scale = 7; uint32 refresh_hz = 8; bool primary = 9; }

message Permissions {
  bool view = 1; bool input = 2; bool clipboard = 3; bool files = 4;
  bool audio = 5; bool restart = 6; bool lock_input = 7; bool privacy_mode = 8;
  bool record = 9; bool whiteboard = 10;
}

message ReceiverReport {               // visor → host cada 100 ms
  uint32 last_frame_id = 1; float loss_rate = 2; uint32 jitter_us = 3;
  uint32 rtt_us = 4; uint32 decode_time_us = 5; uint32 render_time_us = 6;
  uint64 recv_bytes = 7; repeated uint32 nack_frame_ids = 8;
}

message InputEvent { uint64 ts_us = 1; oneof ev {
  MouseMoveAbs mouse_abs = 2; MouseMoveRel mouse_rel = 3; MouseButton button = 4;
  MouseWheel wheel = 5; Key key = 6; TextInput text = 7; ReleaseAll release_all = 8;
}}
message MouseMoveAbs { uint32 monitor = 1; float x = 2; float y = 3; } // 0..1 normalizado
message Key { uint32 scancode = 1; bool extended = 2; bool down = 3; uint32 usb_hid = 4; }

enum SpecialAction { SA_NONE = 0; CTRL_ALT_DEL = 1; LOCK = 2; LOGOFF = 3;
  RESTART = 4; RESTART_AND_RECONNECT = 5; BLOCK_REMOTE_INPUT = 6; PRIVACY_ON = 7; PRIVACY_OFF = 8; }
```

### 8.5 Cabecera de datagrama de vídeo (binaria, NO protobuf, para ahorrar bytes)

```
 0       1       2       3       4       5       6       7
┌───────┬───────┬───────────────┬───────────────┬───────────────┐
│ type  │ flags │  frame_id u16 │ frag_idx u16  │ frag_cnt u16  │
├───────┴───────┴───────────────┴───────────────┴───────────────┤
│ capture_ts_us u32 (reloj del host, relativo a inicio sesión)  │
├───────────────────────────────────────────────────────────────┤
│ payload (NAL units, ≤ max_datagram_size - 12)                 │
└───────────────────────────────────────────────────────────────┘
flags: bit0 keyframe, bit1 FEC parity, bit2 intra-refresh-complete, bit3 last-of-frame
type: 0x01 video, 0x02 cursor-pos, 0x03 audio
```

---

## 9. Pipeline de vídeo de baja latencia

### 9.1 Flujo (Windows, ruta óptima)

```
DXGI Desktop Duplication (AcquireNextFrame, timeout 0-16ms)
   └─► ID3D11Texture2D (BGRA, en GPU)
        └─► Video Processor D3D11 / shader compute: BGRA → NV12 (en GPU)
             └─► NVENC / QSV / AMF (entrada D3D11 directa, sin copiar a CPU)
                  └─► NAL units H.264/HEVC
                       └─► fragmentar + FEC → datagramas QUIC
=== red ===
datagramas → reensamblar (+FEC) → decoder HW (D3D11VA / DXVA) → textura NV12
   └─► wgpu: shader NV12→RGB → swapchain (present mode Mailbox/Immediate)
```

**Cero copias CPU** en todo el camino en Windows con GPU dedicada o integrada moderna.

### 9.2 Captura (trait común)

```rust
pub trait ScreenCapturer: Send {
    fn monitors(&self) -> Result<Vec<MonitorInfo>>;
    fn select(&mut self, monitor_id: u32) -> Result<()>;
    /// Devuelve None si no hay cambios (pantalla estática).
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>>;
}
pub enum FrameData { D3D11(ID3D11Texture2D), Cpu(Vec<u8>, u32 /*stride*/), CvPixelBuffer(..), DmaBuf(..) }
```

| SO | Implementación primaria | Fallback |
|---|---|---|
| Windows | DXGI Desktop Duplication (funciona también en winlogon desde el servicio) | Windows.Graphics.Capture, luego GDI BitBlt |
| macOS | ScreenCaptureKit (`SCStream`, `minimumFrameInterval`, `queueDepth=3`) | CGDisplayStream |
| Linux Wayland | xdg-desktop-portal ScreenCast + PipeWire (DMA-BUF si es posible) | — |
| Linux X11 | XShm + XDamage | XGetImage |

Detalles:
- **Cursor separado**: no se incrusta en el vídeo. Se envía la forma (`CursorShape`, solo cuando cambia, con caché por hash) y la posición por datagrama a 240 Hz máx. El visor dibuja el cursor localmente → sensación de cero latencia al mover el ratón.
- **Pantalla estática**: si no hay cambios, no se codifica nada (0 bitrate). Cada 2 s se manda un "frame de refresco" pequeño para que la calidad converja (refinamiento de calidad: tras 500 ms sin cambios, re-codificar con QP bajo — modo "lossless-ish" para texto nítido).
- Cambios de resolución / rotación / conexión de monitores → recrear capturador y encoder, avisar al visor (`MonitorList`).
- DPI y escalado: coordenadas de ratón normalizadas 0..1 por monitor.

### 9.3 Codificación

Prioridad de encoders (autodetección al arrancar, guardada en caché):
1. NVENC (NVIDIA) — ruta directa con SDK para cero copias
2. Quick Sync (Intel) — vía FFmpeg `h264_qsv`/`hevc_qsv` con `hwdevice d3d11va`
3. AMF (AMD) — vía FFmpeg `h264_amf`/`hevc_amf`
4. VideoToolbox (macOS) — `VTCompressionSession` con `kVTCompressionPropertyKey_RealTime`
5. VAAPI (Linux Intel/AMD)
6. Software `openh264` (o x264 si licencia aceptable → **no**, x264 es GPL; usar openh264)

**Ajustes obligatorios de baja latencia** (para todos los encoders que lo admitan):
- Sin B-frames (`bframes=0`), `gop` infinito.
- **Intra-refresh** (refresco gradual) en lugar de keyframes periódicos → sin picos de bitrate.
- Tuning `ull` / `ultra-low-latency` (NVENC preset `p1`–`p4` según modo), `zerolatency`.
- Rate control **CBR** con VBV de **1 fotograma** (o como mucho 2): `vbv_bufsize = bitrate / fps`.
- 1 slice por fila de macrobloques opcional para empezar a enviar antes (`slices`).
- `async_depth=1`, sin lookahead.
- Keyframe solo bajo petición (`RequestKeyframe`) o al iniciar.
- HEVC/AV1 si ambos extremos los soportan en HW; H.264 siempre como mínimo común.
- **YUV 4:4:4** opcional (modo "texto nítido") si el encoder/decoder lo soportan (NVENC HEVC 4:4:4). Por defecto 4:2:0.

Trait:

```rust
pub trait VideoEncoder: Send {
    fn caps(&self) -> EncoderCaps;
    fn encode(&mut self, frame: &CapturedFrame, force_idr: bool) -> Result<Vec<EncodedChunk>>;
    fn set_bitrate(&mut self, kbps: u32) -> Result<()>;   // sin reiniciar el encoder
    fn set_fps(&mut self, fps: u32) -> Result<()>;
}
```

### 9.4 Modos de calidad (presets visibles en la UI)

| Modo | FPS objetivo | Bitrate inicial | Máx | Códec preferido | Notas |
|---|---|---|---|---|---|
| Mejor velocidad | 60 (120 si el monitor lo da) | 6 Mbps | 20 Mbps | H.264 | preset más rápido, 4:2:0 |
| Equilibrado (defecto) | 60 | 10 Mbps | 40 Mbps | HEVC > H.264 | refinamiento en estático |
| Mejor calidad | 60 | 20 Mbps | 100 Mbps | HEVC 4:4:4 > HEVC | texto nítido |
| Personalizado | slider | slider | slider | selector | escala de resolución 25–100 % |

En LAN gigabit se permite subir el máximo hasta 150 Mbps.

### 9.5 Decodificación y render (visor)
- FFmpeg con `hwaccel` (D3D11VA en Windows, VideoToolbox en macOS, VAAPI en Linux), `flags=low_delay`, `thread_type=slice`, sin buffer de reordenación.
- Interop de texturas: decoder → textura D3D11 compartida → `wgpu` (vía `wgpu-hal` DX12/DX11 interop). Si el interop no es viable, fallback a copia a CPU y subida (documentar en DECISIONS).
- Shader WGSL NV12/P010 → RGB (BT.709, rango limitado/completo según el stream).
- **Present mode**: `Mailbox` si disponible, si no `Immediate`; nunca `Fifo` (añade hasta un fotograma de latencia). Opción "VSync" en ajustes.
- **Sin jitter buffer** para vídeo: se presenta en cuanto se decodifica; si llega un fotograma más nuevo antes de presentar, se descarta el viejo.
- Escalado: "ajustar a ventana", "tamaño original (1:1)", "estirar". Filtro bilineal / Lanczos opcional.
- Pantalla completa, y modo multi-monitor (una ventana por monitor remoto o todos en un lienzo).

### 9.6 Control de bitrate adaptativo (`td-rate`)
- Entrada: `ReceiverReport` cada 100 ms (pérdida, jitter, RTT, bytes recibidos) + estadísticas de quinn.
- Algoritmo: tipo **GCC simplificado** (detección de aumento de retardo de un solo sentido por gradiente) + reacción a pérdida:
  - Pérdida > 10 % → bitrate × 0.7
  - Pérdida 2–10 % → mantener
  - Pérdida < 2 % y retardo estable → bitrate × 1.05 (cada 200 ms, hasta máx)
  - Tendencia de retardo creciente (> 2 ms/100 ms) → bitrate × 0.85
- Si el bitrate cae por debajo del umbral del modo → bajar FPS (60→30) antes que resolución; por debajo de otro umbral → bajar resolución (escala 75 %, 50 %).
- **FEC Reed-Solomon** adaptativo: 0 % paridad si pérdida < 0.5 %, hasta 20 % si hay pérdida sostenida.
- **NACK**: si RTT < 30 ms se piden retransmisiones de fragmentos perdidos (1 intento); si no, se espera al intra-refresh o se pide keyframe.
- Detectar si Tailscale va por **DERP (relay)** (vía LocalAPI) → avisar en la UI y bajar a modo "mejor velocidad" automáticamente.

### 9.7 Audio
- Captura: WASAPI loopback (Windows), ScreenCaptureKit audio (macOS 13+), PipeWire monitor (Linux).
- Opus 48 kHz estéreo, frames de **10 ms**, 96–128 kbps, `OPUS_APPLICATION_RESTRICTED_LOWDELAY`.
- Jitter buffer de audio adaptativo pequeño (20–60 ms). Sincronía A/V aproximada (el audio no espera al vídeo).

---

## 10. Entrada (ratón/teclado)

### 10.1 Captura en el visor
- Desde la ventana `winit`: ratón (absoluto normalizado), botones (izq/der/medio/X1/X2), rueda (vertical y horizontal, alta resolución).
- Teclado por **scancode físico** (no por carácter), para que funcione con cualquier distribución (ES, US…). Enviar también el código USB HID para mapeo cruzado entre SOs.
- **Capturar atajos del sistema** cuando la ventana tiene el foco y la opción está activa: Win, Alt+Tab, Ctrl+Esc (hook de teclado de bajo nivel `WH_KEYBOARD_LL` en Windows; en macOS con CGEventTap).
- Texto IME/Unicode (`TextInput`) como modo alternativo para idiomas con IME.
- Al perder el foco → enviar `ReleaseAll` (evita teclas "pegadas").
- Modo ratón relativo (para juegos/3D) con captura del puntero, toggle en barra.

### 10.2 Inyección en el host
| SO | Método |
|---|---|
| Windows | `SendInput` (con `KEYEVENTF_SCANCODE`, `MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK`). En escritorio seguro, el agente se lanza en `winsta0\winlogon` y llama a `SetThreadDesktop`. Ctrl+Alt+Supr con `SendSAS` desde el servicio (requiere política `SoftwareSASGeneration`, el instalador la configura). |
| macOS | `CGEventPost` (requiere permiso de Accesibilidad; la app guía al usuario para darlo). |
| Linux | Wayland: libei/`RemoteDesktop` portal; X11: XTest; fallback uinput (requiere permisos, regla udev en el paquete). |

- Mapeo de teclas cruzado (Windows ↔ macOS ↔ Linux) con tabla HID en `td-input/src/keymap.rs` + tests exhaustivos.
- Opción "Bloquear entrada del usuario local" (`BlockInput` en Windows, requiere servicio).

---

## 11. Seguridad

Aunque Tailscale ya cifra, TailDesk **no confía ciegamente en la red** (defensa en profundidad).

1. **Identidad del equipo**: par de claves **Ed25519** generado al primer arranque, guardado en el almacén seguro del SO (Windows DPAPI / macOS Keychain / Linux Secret Service, fallback archivo con permisos 0600). El **ID de 9 dígitos** se deriva de `SHA-256(pubkey)` (para mostrar), pero la verificación real es la clave completa.
2. **TOFU + pinning**: la primera vez que conectas con un equipo se muestra su huella (formato `XXXX-XXXX-XXXX-XXXX`); a partir de ahí queda fijada. Si cambia → aviso rojo y conexión bloqueada hasta que el usuario la acepte.
3. **Acceso interactivo**: diálogo en el host con nombre del equipo remoto, usuario de Tailscale (vía LocalAPI `whois`), IP, huella, y toggles de permisos. Timeout de 30 s → rechazo.
4. **Acceso desatendido**: contraseña definida en el host, guardada como **Argon2id**. Autenticación con **SPAKE2** → la contraseña nunca viaja ni siquiera cifrada; ataques offline imposibles a partir del tráfico. Opción "recordar en este visor" guarda un token de sesión firmado (revocable desde el host).
5. **Perfiles de permisos** (como AnyDesk): "Acceso completo", "Solo pantalla", "Personalizado", aplicables por equipo de la libreta.
6. **Lista blanca opcional**: solo permitir conexiones de device_ids concretos o de usuarios Tailscale concretos.
7. **Escucha restringida**: por defecto solo en la interfaz de Tailscale (`100.64.0.0/10`, `fd7a:115c:a1e0::/48`) y rangos LAN privados (`10/8`, `172.16/12`, `192.168/16`, `fe80::/10`, `fc00::/7`). Nunca en IP pública. Configurable ("solo Tailscale", "solo LAN", "ambos").
8. **Rate limiting** de intentos de auth y de conexiones por IP.
9. **Indicador visible** en el host siempre que hay una sesión activa (ventanita/barra con "Desconectar" de un clic), igual que AnyDesk.
10. **Registro de auditoría** local: quién, cuándo, desde dónde, duración, permisos, archivos transferidos.
11. **Actualizaciones** firmadas (Tauri updater con firma minisign) — solo si se publica en GitHub Releases; desactivable.
12. Documento `docs/SECURITY.md` con modelo de amenazas.

---

## 12. Tailscale y LAN

### 12.1 Descubrimiento automático
- **Tailscale**: consultar la **LocalAPI** del demonio local (`/localapi/v0/status`; en Windows por named pipe `\\.\pipe\ProtectedPrefix\Administrators\Tailscale\tailscaled`, en Linux/macOS por socket Unix; fallback ejecutar `tailscale status --json`). Para cada peer online, probar el puerto 47800 (QUIC ping de 1 RTT con ALPN `taildesk/1-probe`) y mostrar los que tienen TailDesk.
- **LAN**: anunciar y buscar `_taildesk._udp.local` por mDNS con TXT `id=…, name=…, v=…`.
- **Manual**: escribir ID / nombre MagicDNS / IP.
- La pantalla principal muestra "Equipos en tu red" agrupados: *Tailscale* y *Red local*, con icono de SO, estado online y RTT.

### 12.2 Elegir la mejor ruta
Si un equipo es alcanzable por LAN **y** por Tailscale, preferir LAN directa (menos overhead). Probar ambas en paralelo (happy eyeballs) y quedarse con la de menor RTT.

### 12.3 Indicador de ruta
Mostrar en la barra de sesión: `LAN directa` / `Tailscale directo` / `Tailscale vía DERP (relay)` con el RTT. En DERP, enlace a `docs/TAILSCALE.md` con consejos.

### 12.4 Guía `docs/TAILSCALE.md` (el agente debe escribirla) con:
- Instalar Tailscale en ambos equipos con la misma cuenta (o compartir el equipo).
- Activar **MagicDNS**.
- Comprobar conexión directa: `tailscale ping <equipo>` (debe decir "via direct", no "via DERP").
- Si sale DERP: abrir/reenviar **UDP 41641** en el router del host, evitar NAT doble/CGNAT, desactivar VPNs que interfieran.
- Desactivar exit node mientras se usa TailDesk en LAN.
- ACL de ejemplo para restringir el puerto 47800 a tus dispositivos.
- Opcional: Wake-on-LAN usando un nodo Tailscale siempre encendido de la misma LAN (Raspberry Pi) como "despertador".

### 12.5 Opcional futuro (no bloqueante)
Integrar `tsnet` (librería Go de Tailscale) como sidecar para equipos sin Tailscale instalado. Marcado como **P3, fuera de v1**.

---

## 13. Diseño completo (UI/UX + sistema de diseño)

> Esta sección es **vinculante**. El agente NO improvisa estilos: todo color, tamaño, espaciado, animación y texto sale de aquí. Si falta algo, se deriva de estos tokens y se apunta en `DECISIONS.md`.
>
> Identidad propia, **no** se parece visualmente a AnyDesk (AnyDesk usa rojo/naranja; TailDesk usa noche + verde azulado eléctrico). Lo que sí se copia es la **lógica de uso**: todo lo importante en 1–2 clics.

### 13.1 Principios de diseño

1. **La pantalla remota es la protagonista.** En sesión, la interfaz desaparece (barra auto-ocultable, sin bordes).
2. **Conectar en un gesto.** Desde abrir la app hasta ver el otro PC: escribir/elegir equipo → Enter.
3. **Estado siempre visible.** Ruta (LAN / Tailscale / relay), calidad y seguridad nunca están escondidas.
4. **Oscuro por defecto**, claro disponible y "seguir sistema".
5. **Denso pero respirable**: herramienta de trabajo, no web de marketing.
6. **Rápido**: ninguna animación > 320 ms; nada bloquea la entrada.
7. **Accesible**: contraste WCAG AA, todo usable con teclado, lectores de pantalla.

### 13.2 Tokens de color

#### Tema oscuro (por defecto)

| Token | Hex | Uso |
|---|---|---|
| `--bg-base` | `#0B0E14` | Fondo de la app |
| `--bg-surface` | `#121722` | Paneles, sidebar, tarjetas |
| `--bg-elevated` | `#1A2030` | Menús, diálogos, hover de tarjeta |
| `--bg-sunken` | `#080A0F` | Campos de texto, zonas hundidas |
| `--bg-overlay` | `rgba(11,14,20,0.72)` + `backdrop-blur(16px)` | Barra de sesión, overlays |
| `--border-subtle` | `#232B3D` | Separadores, bordes de tarjeta |
| `--border-strong` | `#2F3A52` | Bordes de inputs, hover |
| `--text-primary` | `#E8ECF4` | Texto principal |
| `--text-secondary` | `#A3ADC2` | Texto secundario, etiquetas |
| `--text-tertiary` | `#6B7690` | Placeholders, ayudas |
| `--text-disabled` | `#4A536A` | Deshabilitado |
| `--brand` | `#2DD4BF` | Color principal (botones, foco, enlaces) |
| `--brand-hover` | `#5EEAD4` | Hover |
| `--brand-pressed` | `#14B8A6` | Pulsado |
| `--brand-subtle` | `rgba(45,212,191,0.12)` | Fondos suaves de selección |
| `--on-brand` | `#04201C` | Texto sobre botón principal |
| `--accent` | `#7C5CFF` | Acento secundario (grabación, pizarra, destacados) |
| `--success` | `#22C55E` | OK, LAN, conectado |
| `--warning` | `#F5B544` | Relay DERP, avisos |
| `--danger` | `#F05252` | Errores, desconectar, rechazar |
| `--info` | `#3B9EFF` | Información |

#### Tema claro

| Token | Hex |
|---|---|
| `--bg-base` | `#F6F8FB` |
| `--bg-surface` | `#FFFFFF` |
| `--bg-elevated` | `#FFFFFF` (con sombra `md`) |
| `--bg-sunken` | `#EEF1F6` |
| `--bg-overlay` | `rgba(255,255,255,0.78)` + blur 16px |
| `--border-subtle` | `#E2E7F0` |
| `--border-strong` | `#CBD3E1` |
| `--text-primary` | `#0E1320` |
| `--text-secondary` | `#4B5568` |
| `--text-tertiary` | `#7A8499` |
| `--text-disabled` | `#A9B1C2` |
| `--brand` | `#0D9488` |
| `--brand-hover` | `#0F766E` |
| `--brand-pressed` | `#115E59` |
| `--brand-subtle` | `rgba(13,148,136,0.10)` |
| `--on-brand` | `#FFFFFF` |
| `--accent` | `#6D4AFF` |
| `--success` | `#16A34A` · `--warning` `#D97706` · `--danger` `#DC2626` · `--info` `#2563EB` |

#### Colores semánticos de conexión (ambos temas)

| Estado | Color | Etiqueta UI | Icono |
|---|---|---|---|
| LAN directa | `--success` | "LAN · 2 ms" | `network` |
| Tailscale directo | `--brand` | "Tailscale · 14 ms" | `shield-check` |
| Tailscale vía relay (DERP) | `--warning` | "Relay · 48 ms" | `radio-tower` |
| Conexión mala (pérdida > 5 % o RTT > 150 ms) | `--danger` | "Inestable" | `wifi-off` |
| Offline | `--text-disabled` | "Desconectado" | `circle-off` |

Punto de estado: círculo de 8 px; cuando está online lleva un halo animado (`pulse`, 2 s, opacidad 0.6→0) solo si el equipo tiene sesión activa.

### 13.3 Tipografía

- **UI**: **Inter** (variable, pesos 400/500/600/700). Activar `font-feature-settings: "cv11", "ss01", "tnum"` en números de métricas.
- **Monoespaciada**: **JetBrains Mono** (400/600) para IDs, IPs, huellas, métricas, logs.
- Las fuentes se **empaquetan en la app** (`apps/desktop/src/assets/fonts/`), nunca CDN (la app debe funcionar sin Internet). Licencia OFL, compatible.

| Estilo | Tamaño / interlineado | Peso | Uso |
|---|---|---|---|
| `display` | 32 / 40 | 700 | Título del onboarding |
| `h1` | 24 / 32 | 600 | Título de pantalla |
| `h2` | 20 / 28 | 600 | Secciones |
| `h3` | 16 / 24 | 600 | Títulos de tarjeta / diálogo |
| `body` | 14 / 20 | 400 | Texto general |
| `body-strong` | 14 / 20 | 500 | Etiquetas, botones |
| `body-sm` | 13 / 18 | 400 | Texto secundario |
| `caption` | 12 / 16 | 500 | Badges, metadatos (MAYÚSCULAS no, siempre frase) |
| `mono-id` | 28 / 36 | 600, `letter-spacing: 0.04em` | ID grande de "Este equipo" (formato `482 913 077`) |
| `mono` | 13 / 18 | 400 | IPs, huellas, métricas |

### 13.4 Espaciado, radios, sombras, capas

- **Espaciado** (base 4 px): `0, 2, 4, 8, 12, 16, 20, 24, 32, 40, 48, 64`.
- **Radios**: `sm 6px` (badges, inputs pequeños) · `md 10px` (botones, inputs) · `lg 14px` (tarjetas) · `xl 20px` (diálogos, barra de sesión) · `full` (píldoras, avatares).
- **Sombras (oscuro)**: `sm: 0 1px 2px rgba(0,0,0,.4)` · `md: 0 4px 16px rgba(0,0,0,.45)` · `lg: 0 12px 40px rgba(0,0,0,.55)` · `glow-brand: 0 0 0 1px rgba(45,212,191,.4), 0 0 24px rgba(45,212,191,.18)` (tarjeta seleccionada / foco de la barra de dirección).
- **Sombras (claro)**: mismas con opacidades `.06 / .08 / .12`.
- **Z-index**: base 0 · sticky 10 · dropdown 100 · toolbar de sesión 200 · diálogo 300 · toast 400 · tooltip 500.
- **Foco**: anillo `2px solid var(--brand)` + `offset 2px`, siempre visible con teclado (`:focus-visible`).

### 13.5 Movimiento

| Token | Valor | Uso |
|---|---|---|
| `--dur-fast` | 120 ms | hover, toggles |
| `--dur-base` | 180 ms | menús, tooltips |
| `--dur-slow` | 240 ms | diálogos, paneles laterales |
| `--dur-slower` | 320 ms | barra de sesión aparecer/ocultar, transición a pantalla completa |
| `--ease-standard` | `cubic-bezier(0.2, 0.8, 0.2, 1)` | general |
| `--ease-emphasized` | `cubic-bezier(0.3, 0, 0, 1)` | entradas de diálogos |
| `--ease-exit` | `cubic-bezier(0.4, 0, 1, 1)` | salidas |

Animaciones definidas:
- **Diálogo**: entra `opacity 0→1` + `scale 0.96→1` (240 ms emphasized); sale 180 ms exit.
- **Tarjeta de equipo hover**: `translateY(-2px)`, borde a `--border-strong`, sombra `md` (120 ms).
- **Barra de sesión**: baja desde `-56px` con fade (320 ms); se oculta tras **2 s** sin ratón cerca.
- **Conectando**: anillo de progreso girando + pasos que se marcan con check (ver 13.9.3).
- **Toast**: entra deslizando desde abajo-derecha 16 px (180 ms).
- **Skeletons**: shimmer 1.4 s lineal.
- `prefers-reduced-motion: reduce` → todas las animaciones a 0 ms excepto cambios de opacidad (≤ 120 ms).

### 13.6 Iconografía y logo

- Librería: **lucide-react**, tamaño 16 px (en texto), 20 px (botones de toolbar), 24 px (acciones grandes). Trazo 1.75 px.
- Iconos de SO en tarjetas: Windows, Apple, Linux (pingüino), Android — usar iconos genéricos dibujados propios o `simple-icons` (licencia CC0), monocromos en `--text-secondary`.

#### Logo (SVG oficial, el agente lo usa tal cual)

Concepto: dos pantallas redondeadas solapadas unidas por un nodo (conexión directa punto a punto).

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <defs>
    <linearGradient id="tdg" x1="8" y1="8" x2="56" y2="56" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#5EEAD4"/>
      <stop offset="1" stop-color="#14B8A6"/>
    </linearGradient>
  </defs>
  <rect x="6" y="10" width="32" height="24" rx="6" stroke="url(#tdg)" stroke-width="4"/>
  <rect x="26" y="30" width="32" height="24" rx="6" fill="#0B0E14" stroke="url(#tdg)" stroke-width="4"/>
  <circle cx="32" cy="32" r="4.5" fill="#7C5CFF"/>
</svg>
```

- **Icono de app**: el mismo logo sobre fondo `#0B0E14` con radio 22 % (squircle), exportado a `32, 64, 128, 256, 512, 1024 px`, `.ico` (Windows) e `.icns` (macOS) con `pnpm tauri icon`.
- **Icono de bandeja**: versión monocroma (solo trazos, blanco en oscuro / negro en claro). Variante con punto verde cuando hay sesión activa entrante y punto naranja cuando hay petición pendiente.
- **Wordmark**: "TailDesk" en Inter 700, `letter-spacing: -0.01em`, "Tail" en `--text-primary` y "Desk" en `--brand`.

### 13.7 Implementación de tokens (obligatorio)

`apps/desktop/src/styles/tokens.css`:

```css
:root, [data-theme="dark"] {
  --bg-base:#0B0E14; --bg-surface:#121722; --bg-elevated:#1A2030; --bg-sunken:#080A0F;
  --border-subtle:#232B3D; --border-strong:#2F3A52;
  --text-primary:#E8ECF4; --text-secondary:#A3ADC2; --text-tertiary:#6B7690; --text-disabled:#4A536A;
  --brand:#2DD4BF; --brand-hover:#5EEAD4; --brand-pressed:#14B8A6; --brand-subtle:rgba(45,212,191,.12); --on-brand:#04201C;
  --accent:#7C5CFF; --success:#22C55E; --warning:#F5B544; --danger:#F05252; --info:#3B9EFF;
  --radius-sm:6px; --radius-md:10px; --radius-lg:14px; --radius-xl:20px;
  --dur-fast:120ms; --dur-base:180ms; --dur-slow:240ms; --dur-slower:320ms;
  --ease-standard:cubic-bezier(.2,.8,.2,1); --ease-emphasized:cubic-bezier(.3,0,0,1); --ease-exit:cubic-bezier(.4,0,1,1);
  color-scheme: dark;
}
[data-theme="light"] {
  --bg-base:#F6F8FB; --bg-surface:#FFFFFF; --bg-elevated:#FFFFFF; --bg-sunken:#EEF1F6;
  --border-subtle:#E2E7F0; --border-strong:#CBD3E1;
  --text-primary:#0E1320; --text-secondary:#4B5568; --text-tertiary:#7A8499; --text-disabled:#A9B1C2;
  --brand:#0D9488; --brand-hover:#0F766E; --brand-pressed:#115E59; --brand-subtle:rgba(13,148,136,.10); --on-brand:#FFFFFF;
  --accent:#6D4AFF; --success:#16A34A; --warning:#D97706; --danger:#DC2626; --info:#2563EB;
  color-scheme: light;
}
@media (prefers-reduced-motion: reduce) {
  :root { --dur-fast:0ms; --dur-base:0ms; --dur-slow:0ms; --dur-slower:0ms; }
}
```

`tailwind.config.ts` mapea estos tokens (`colors.bg.base = "var(--bg-base)"`, etc.). **Prohibido** usar colores Tailwind sueltos (`bg-gray-800`) en componentes: solo tokens. Regla de lint (`eslint-plugin-tailwindcss` + regla custom o revisión con grep en CI) que falle si aparece un color no-token.

Los colores también se exportan a Rust (`crates/td-render/src/theme.rs`) para lo que se dibuja con wgpu (cursor local, borde de foco, overlay de conexión perdida).

### 13.8 Componentes (especificación)

Todos en `apps/desktop/src/components/ui/` (basados en shadcn/Radix, restilizados con tokens). Cada componente con historia en **Storybook** (o página `/_design` interna en modo dev) mostrando todos sus estados.

| Componente | Especificación |
|---|---|
| **Button** | Variantes: `primary` (fondo `--brand`, texto `--on-brand`), `secondary` (fondo `--bg-elevated`, borde `--border-strong`), `ghost` (transparente, hover `--bg-elevated`), `danger` (fondo `--danger`, texto blanco), `icon` (cuadrado). Alturas: `sm 32px`, `md 36px`, `lg 44px`. Padding horizontal 12/14/18 px. Radio `md`. Estados: hover, pressed (`scale .98`), focus, disabled (opacidad .45), loading (spinner 16 px sustituye al icono, texto se mantiene). |
| **AddressBar** | Input principal de conexión. Alto **48 px**, radio `lg`, fondo `--bg-sunken`, icono `search` 18 px a la izquierda, botón `primary` "Conectar" (icono `arrow-right`) integrado a la derecha. Placeholder: "ID, nombre o IP del equipo". Foco: sombra `glow-brand`. Autocompletado: lista desplegable con equipos (icono SO, nombre, ID en mono, badge de ruta). Atajo global `Ctrl+L`/`⌘L` para enfocarla. Al pegar un ID con espacios o guiones se normaliza. |
| **DeviceCard** | 232 × 196 px (grid adaptable, `gap 16`). Arriba miniatura 16:9 (232×130) de la última sesión, con fondo degradado y icono SO si no hay miniatura. Abajo: nombre (`h3`, truncado), ID (`mono`, `--text-tertiary`), badge de ruta + RTT. Punto de estado arriba a la derecha de la miniatura. Hover: botones flotantes sobre la miniatura: "Conectar" (primary sm), "Solo ver" (icon `eye`), "Archivos" (icon `folder`), "⋯" (menú). Doble clic = conectar. Clic derecho = menú contextual. Estado seleccionado: borde `--brand` + `glow-brand`. |
| **DeviceRow** | Variante en lista (vista lista/cuadrícula conmutables): alto 56 px, columnas: SO · nombre · ID · ruta/RTT · última conexión · acciones. |
| **ConnectionBadge** | Píldora alto 22 px, radio full, fondo color semántico al 14 % de opacidad, texto/icono en el color semántico, `caption`. Ej: `● Tailscale · 14 ms`. |
| **StatusDot** | 8 px, colores 13.2, halo opcional. |
| **IdDisplay** | ID en `mono-id`, grupos de 3 separados por espacio fino, botón copiar (icon `copy` → `check` 1.5 s + toast "ID copiado"). |
| **Toggle (Switch)** | 36×20 px, pulgar 16 px, on = `--brand`. Con etiqueta a la izquierda y descripción opcional `body-sm`. |
| **Checkbox / Radio** | 16 px, radio 4 px / full, marcado `--brand`. |
| **Select / Combobox** | Alto 36 px, igual estilo que input. |
| **Slider** | Pista 4 px `--border-strong`, relleno `--brand`, pulgar 16 px blanco con borde `--brand`; valor mostrado a la derecha en `mono`. |
| **Tabs** | Subrayado 2 px `--brand` animado (180 ms) bajo la pestaña activa. Pestañas de sesión: estilo "navegador" con miniatura 16 px + nombre + `x`, máximo 220 px de ancho, arrastrables para reordenar o sacar a ventana nueva. |
| **Dialog** | Ancho 440 (sm) / 560 (md) / 720 (lg). Radio `xl`, fondo `--bg-elevated`, sombra `lg`, padding 24. Título `h3`, cuerpo `body`, botones abajo a la derecha (primario a la derecha). Fondo detrás `rgba(0,0,0,.5)`. `Esc` cierra (salvo diálogos de seguridad). |
| **Toast** | Abajo-derecha, ancho 360, radio `lg`, icono de estado, título + descripción, acción opcional, autocierre 4 s (errores 8 s). Máx 3 apilados. |
| **Tooltip** | Fondo `--bg-elevated`, `body-sm`, retardo 400 ms, incluye atajo de teclado si existe (`kbd` en mono). |
| **ContextMenu / DropdownMenu** | Ancho mín 200, items 32 px, iconos 16 px, separadores, atajos alineados a la derecha, items peligrosos en `--danger`. |
| **ProgressBar** | 6 px, radio full, relleno `--brand`; indeterminado con barra deslizante. En transferencias: + velocidad y tiempo restante en `mono`. |
| **Kbd** | Tecla: `mono` 12 px, padding 2×6, borde `--border-strong`, radio `sm`. |
| **EmptyState** | Ilustración simple (icono lucide 48 px dentro de círculo `--brand-subtle` 96 px), título `h3`, texto `body-sm`, botón opcional. |
| **Skeleton** | Bloques `--bg-elevated` con shimmer. |
| **Avatar de equipo** | Círculo 40 px con inicial o emoji elegido por el usuario y color derivado del ID (8 colores de la paleta ajustados para AA). |

### 13.9 Pantallas (especificación detallada)

#### 13.9.1 Ventana principal

- Tamaño por defecto **1200 × 760**, mínimo **960 × 640**. Recuerda posición y tamaño.
- **Sin marco nativo** (`decorations: false`) con **barra de título propia** de 40 px: logo 20 px + wordmark a la izquierda, zona arrastrable, botones minimizar/maximizar/cerrar a la derecha (en macOS, semáforos nativos a la izquierda con `titleBarStyle: Overlay`).
- **Cerrar** la ventana principal = minimizar a bandeja (configurable), la app sigue aceptando conexiones.

```
┌─────────────────────────────────────────────────────────────────────────────────┐
│ ◧ TailDesk                                                         ─   ▢   ✕    │ 40px barra título
├──────────────────────────┬──────────────────────────────────────────────────────┤
│                          │  ┌────────────────────────────────────────────────┐  │
│  ESTE EQUIPO             │  │ 🔍  ID, nombre o IP del equipo        [Conectar →]│  │ AddressBar 48px
│  ┌────────────────────┐  │  └────────────────────────────────────────────────┘  │
│  │  482 913 077   ⧉   │  │                                                      │
│  │  WORKSTATION-1     │  │  [Equipos en tu red] [Recientes] [Favoritos] [Libreta]│ Tabs
│  │  100.84.12.7 · LAN │  │                                          ▦ ☰  ⟳     │ vista + refrescar
│  │  192.168.1.40      │  │                                                      │
│  └────────────────────┘  │  TAILSCALE (3)                                       │
│                          │  ┌─────────┐ ┌─────────┐ ┌─────────┐                 │
│  Acceso desatendido      │  │ ▓▓▓▓▓▓▓ │ │ ▓▓▓▓▓▓▓ │ │ ▓▓▓▓▓▓▓ │                 │
│  ● Activado    [Editar]  │  │PC-Casa ●│ │Oficina ●│ │Portátil○│                 │
│                          │  │391 004 2│ │771 230 9│ │118 220 4│                 │
│  Solicitudes entrantes   │  │●TS 14ms │ │●Relay48 │ │Offline  │                 │
│  ● Aceptando             │  └─────────┘ └─────────┘ └─────────┘                 │
│                          │                                                      │
│  Tailscale: ✓ conectado  │  RED LOCAL (1)                                       │
│  tailnet: user@          │  ┌─────────┐                                         │
│                          │  │ ▓▓▓▓▓▓▓ │                                         │
│                          │  │Salón-TV●│                                         │
│                          │  │●LAN 2ms │                                         │
│                          │  └─────────┘                                         │
│ ─────────────────────    │                                                      │
│ ⚙ Ajustes   ? Ayuda      │                                                      │
└──────────────────────────┴──────────────────────────────────────────────────────┘
   Sidebar 280px                       Contenido (padding 24px)
```

- **Sidebar (280 px, `--bg-surface`, borde derecho `--border-subtle`)**:
  - Bloque "Este equipo": `caption` "ESTE EQUIPO" (aquí sí mayúsculas, `letter-spacing .06em`, `--text-tertiary`), `IdDisplay`, nombre del equipo (editable con clic), IPs Tailscale y LAN en `mono` (clic = copiar).
  - "Acceso desatendido": estado + botón "Editar" → diálogo de contraseña.
  - "Solicitudes entrantes": selector rápido `Aceptando` / `Solo desatendido` / `Bloqueadas`.
  - Estado de Tailscale: ✓ conectado (con nombre de tailnet) / ⚠ no instalado (enlace a guía) / ⚠ detenido.
  - Abajo: Ajustes, Ayuda, versión en `caption`.
- **Contenido**: AddressBar, pestañas, grupos con encabezado `caption` y contador, grid de `DeviceCard`.
- **Libreta de direcciones**: árbol de carpetas/etiquetas a la izquierda (200 px) + grid; botón "+ Añadir equipo" (diálogo: ID/nombre/IP, alias, etiquetas, perfil de permisos, contraseña guardada opcional).
- **Estados vacíos**:
  - Sin equipos en red: "Aún no vemos otros equipos. Instala TailDesk en otro PC de tu red o de tu tailnet." + botón "Cómo conectar equipos".
  - Tailscale no instalado: "Tailscale no está instalado. Puedes usar TailDesk en tu red local, o instalar Tailscale para conectarte desde cualquier sitio." + "Ver guía".

#### 13.9.2 Onboarding (primer arranque)

Diálogo grande 720 × 520, 3 pasos con indicador de puntos:
1. **Bienvenida** — logo animado (las dos pantallas se deslizan hasta solaparse, 600 ms, solo aquí), `display` "Tu escritorio, desde cualquier sitio", texto corto, botón "Empezar".
2. **Nombre y red** — campo "Nombre de este equipo" (prellenado con hostname), comprobación automática de Tailscale con check/aviso, selector "Aceptar conexiones desde: Tailscale y red local / Solo Tailscale / Solo red local".
3. **Acceso desatendido** (opcional) — toggle + contraseña ×2 con medidor de fuerza (mín. 10 caracteres para activarlo), aviso de seguridad en `--warning`. Botones "Saltar" / "Terminar".
En Windows, si no se instaló el servicio (modo portable): banner informativo "En modo portable no podrás controlar la pantalla de inicio de sesión ni los avisos de administrador. [Instalar TailDesk]".
En macOS: paso extra con tarjetas para conceder **Grabación de pantalla** y **Accesibilidad**, botón que abre Ajustes del Sistema y check automático cuando se conceden.

#### 13.9.3 Conectando

Al pulsar Conectar se abre la **ventana de sesión** directamente con un panel central (360 px) sobre fondo `--bg-base`:

```
            ◧  (logo con anillo de progreso girando)
              Conectando con PC-Casa
              391 004 221 · Tailscale

        ✓ Buscando la mejor ruta      LAN ✗  Tailscale ✓ 14 ms
        ✓ Conexión cifrada
        ◌ Esperando a que acepten…    (0:12)
        ○ Iniciando vídeo

                     [ Cancelar ]
```

- Pasos con check animado (120 ms). Si el host requiere contraseña: el paso 3 se convierte en campo de contraseña + checkbox "Recordar en este equipo" + "Entrar".
- **Primera conexión**: diálogo de huella: "Es la primera vez que te conectas a **PC-Casa**. Comprueba que la huella coincide con la que aparece en ese equipo (Ajustes › Seguridad):" + huella en `mono` grande `7F3A-91C2-0B44-E6D1` + "Confiar y conectar" / "Cancelar".
- **Huella cambiada**: diálogo rojo (borde `--danger`, icono `shield-alert`): "¡La identidad de PC-Casa ha cambiado! Esto puede ser una reinstalación o un intento de suplantación." Botones: "Cancelar" (primario) y "Confiar en la nueva identidad" (danger, requiere escribir el nombre del equipo para habilitarse).
- Errores (con botón "Reintentar" y "Ver detalles"):
  - Rechazado: "PC-Casa ha rechazado la conexión."
  - Timeout de aceptación: "Nadie ha respondido en PC-Casa."
  - No alcanzable: "No se puede llegar a PC-Casa. ¿Está encendido y con TailDesk abierto? Comprueba Tailscale con `tailscale ping pc-casa`."
  - Contraseña incorrecta: "Contraseña incorrecta. Te quedan N intentos." / bloqueado: "Demasiados intentos. Prueba de nuevo en 0:30."
  - Versión incompatible: "PC-Casa usa una versión incompatible de TailDesk (1.x). Actualiza ambos equipos."

#### 13.9.4 Ventana de sesión

- Ventana nativa winit + wgpu (vídeo). Sin bordes en pantalla completa; en ventana, barra de título propia de 32 px que se oculta junto con la toolbar.
- **Implementación de la toolbar**: ventana Tauri secundaria **transparente, sin marco, siempre encima y "owned"** por la ventana de sesión, reposicionada en cada movimiento/redimensionado (registrar decisión en `DECISIONS.md`; alternativa si da problemas: dibujar la toolbar con `egui` dentro de wgpu usando los mismos tokens).
- **Toolbar flotante**: píldora centrada arriba, alto **44 px**, radio `xl`, fondo `--bg-overlay` con blur, sombra `lg`, margen superior 12 px. Aparece al acercar el ratón a los 8 px superiores o con `Ctrl+Alt+T`; se oculta tras 2 s. Botón "chincheta" para fijarla.

```
 ╭──────────────────────────────────────────────────────────────────────────────────────╮
 │ ●TS 14ms │ 🖥1 ▾ │ ⚡Equilibrado ▾ │ ⤢ ▾ │ ⌨ ▾ │ 📋 │ 📁 │ 💬 │ 🔊 │ ⏺ │ ✎ │ 📈 │ ⋯ │ ✕ Desconectar │
 ╰──────────────────────────────────────────────────────────────────────────────────────╯
```

| Botón | Contenido del menú |
|---|---|
| Estado conexión | Popover: ruta, RTT, pérdida, bitrate, códec, encoder, FPS, resolución; enlace "Mejorar conexión" (guía Tailscale) |
| Monitores | Lista de monitores con miniatura y resolución, "Ver todos", "Siguiente monitor" (`Ctrl+Alt+→`) |
| Calidad | Radio: Mejor velocidad / Equilibrado / Mejor calidad / Personalizado (abre panel con sliders FPS, bitrate máx, escala de resolución, códec, 4:4:4, VSync) |
| Vista | Ajustar a ventana / Tamaño original / Estirar / Pantalla completa (`F11` / `Ctrl+Alt+Enter`) / Mostrar cursor remoto |
| Teclado | Ctrl+Alt+Supr, Enviar Win, Enviar Alt+Tab, Capturar atajos del sistema (toggle), Ratón relativo (toggle), Bloquear entrada del usuario remoto, Modo privacidad |
| Portapapeles | Toggle sincronizar, "Enviar texto…" (escribe un texto en el remoto) |
| Archivos | Abre gestor de archivos (panel lateral derecho 420 px o ventana) |
| Chat | Panel lateral derecho 340 px, contador de no leídos en badge `--accent` |
| Audio | Toggle + slider volumen |
| Grabar | Inicia/para grabación; mientras graba, el icono es un punto `--danger` parpadeante y aparece "REC 00:42" |
| Pizarra | Activa overlay de dibujo: colores (brand, accent, warning, danger, blanco), grosor, borrar todo |
| Métricas | Muestra/oculta overlay (`Ctrl+Alt+M`) |
| ⋯ | Reiniciar, Reiniciar y reconectar, Bloquear equipo, Cerrar sesión de usuario, Captura de pantalla (guarda PNG), Información de sesión |
| Desconectar | Botón `danger` sm; `Ctrl+Alt+F4` |

- **Overlay de métricas**: esquina superior izquierda, panel 260 px, fondo `--bg-overlay`, `mono` 12 px, filas: `FPS 60 · 1920×1080 · HEVC (NVENC)`, `Bitrate 14.2 Mbps`, `RTT 14 ms · Pérdida 0.1 %`, barras horizontales apiladas por etapa (captura / encode / red / decode / render) con sus ms y total estimado. Mini gráfico de RTT de los últimos 30 s (sparkline 220×32, color `--brand`).
- **Conexión perdida**: el último fotograma se queda con desenfoque 8 px y oscurecido 50 %; panel central "Reconectando… (intento 2)" con spinner; tras 30 s, botones "Reintentar" / "Cerrar".
- **Sin permiso de control** (solo ver): badge fijo arriba-izquierda "👁 Solo visualización".
- **Cursor**: el visor dibuja el cursor remoto localmente; en modo ratón relativo se oculta el cursor local.

#### 13.9.5 Diálogo de petición entrante (en el equipo controlado)

Ventana propia, **siempre encima**, centrada, 440 × 600, no se puede cerrar con `Esc` (solo Aceptar/Rechazar). Sonido corto opcional. Icono de bandeja con punto naranja.

```
 ┌────────────────────────────────────────────┐
 │           (avatar 64px del equipo)         │
 │      PC-Oficina quiere conectarse          │ h2
 │   office@tailnet · 100.92.4.18 · Tailscale │ body-sm secondary
 │   Huella: 7F3A-91C2-0B44-E6D1   (primera vez)│ mono, badge "Nuevo" accent
 │                                            │
 │  PERMISOS                                  │
 │  Ver pantalla                    [●━━] on  │ (bloqueado on)
 │  Controlar teclado y ratón       [●━━] on  │
 │  Portapapeles                    [●━━] on  │
 │  Transferir archivos             [●━━] on  │
 │  Escuchar audio                  [━━○] off │
 │  Reiniciar el equipo             [━━○] off │
 │  Bloquear mi teclado y ratón     [━━○] off │
 │  Grabar la sesión                [━━○] off │
 │  Perfil: [Acceso completo ▾]               │
 │  ☐ Recordar para este equipo               │
 │                                            │
 │  [   Rechazar   ]  [   Aceptar  (0:24)  ]  │ danger-secondary / primary lg
 └────────────────────────────────────────────┘
```

- Cuenta atrás de 30 s visible en el botón; al llegar a 0 → rechazo.
- Si viene por **relay** o es la **primera vez**, se muestra un aviso `--warning` encima de los permisos.

#### 13.9.6 Indicador de sesión activa (equipo controlado)

Píldora flotante abajo-derecha, 300 × 56, arrastrable, siempre encima, fondo `--bg-overlay`:
`(avatar 32) PC-Oficina · 12:04 · [⚙ permisos] [💬] [✕ Desconectar]`.
- Borde de 2 px `--brand` alrededor de toda la pantalla controlada (opcional, activado por defecto) para que el usuario sepa que le están viendo.
- Clic en ⚙ despliega los mismos toggles de permisos, editables en caliente.
- Si se está grabando: punto rojo + "Te están grabando".

#### 13.9.7 Gestor de archivos

Panel lateral (420 px) o ventana independiente 1000 × 640 (botón "Abrir en ventana"):

```
 ┌─────────────── ESTE EQUIPO ───────────────┬─────────────── PC-CASA ───────────────────┐
 │ ← → ↑  C:\Users\user\Desktop       ⟳ + ⋯ │ ← → ↑  D:\Proyectos               ⟳ + ⋯ │
 │ Nombre              Tamaño   Modificado   │ Nombre              Tamaño   Modificado   │
 │ 📁 proyectos        —        hoy 16:20    │ 📁 renders          —        ayer         │
 │ 📄 plan.md          42 KB    hoy 16:58    │ 🎞 video_final.mp4  2.1 GB   lun          │
 │ ...                                       │ ...                                       │
 ├───────────────────────────────────────────┴───────────────────────────────────────────┤
 │ TRANSFERENCIAS                                                          [Limpiar]       │
 │ ⬆ video_final.mp4  ▓▓▓▓▓▓▓▓░░░░ 64%  1.3/2.1 GB  98 MB/s  0:08 restantes  ⏸ ✕        │
 └────────────────────────────────────────────────────────────────────────────────────────┘
```

- Filas 32 px, selección múltiple (Shift/Ctrl), arrastrar entre paneles = copiar, botones centrales `→` `←`.
- Conflictos: diálogo "Reemplazar / Saltar / Mantener ambos" + "Aplicar a todos".
- Errores por archivo en `--danger` con reintento.

#### 13.9.8 Chat

Panel lateral 340 px: burbujas propias a la derecha (`--brand-subtle`, texto `--text-primary`), ajenas a la izquierda (`--bg-elevated`), hora en `caption`, input abajo con Enter para enviar y Shift+Enter salto de línea. Notificación toast si el panel está cerrado.

#### 13.9.9 Ajustes

Ventana/página con navegación lateral (220 px) y contenido (máx. ancho 720 px):

| Sección | Contenido |
|---|---|
| General | Idioma, tema (Oscuro/Claro/Sistema), iniciar con el sistema, cerrar = minimizar a bandeja, nombre del equipo, avatar |
| Seguridad | Acceso desatendido (contraseña, cambiar, desactivar), solicitudes entrantes (Aceptar/Solo desatendido/Bloquear), perfiles de permisos (CRUD), lista blanca, equipos de confianza (huellas, revocar), tokens "recordar" (revocar), mostrar huella propia |
| Pantalla | Calidad por defecto, códec preferido, encoder HW (Auto/NVENC/QSV/AMF/Software), VSync, escalado, mostrar cursor remoto, borde de "te están viendo" |
| Audio | Activar por defecto, dispositivo de salida |
| Entrada | Capturar atajos del sistema, tabla de atajos de TailDesk editable |
| Red | Puerto, interfaces (Tailscale/LAN/ambas), preferir LAN, estado de Tailscale, botón "Probar conexión con…" |
| Grabación | Carpeta, grabar automáticamente (entrantes/salientes) |
| Privacidad | Modo privacidad permitido, registro de auditoría (ver/exportar/borrar) |
| Avanzado | Nivel de log, abrir carpeta de logs, exportar diagnóstico, restablecer ajustes |
| Acerca de | Versión, actualizaciones, licencias de terceros |

Patrón de fila de ajuste: etiqueta `body-strong` + descripción `body-sm --text-secondary` a la izquierda, control a la derecha, separador `--border-subtle`, alto mínimo 56 px. Los cambios se guardan al instante (toast "Guardado" solo para cambios de seguridad).

#### 13.9.10 Bandeja del sistema

Menú: "Abrir TailDesk", ID (clic = copiar), "Solicitudes: Aceptando ▸", sesiones activas (con "Desconectar"), "Ajustes", "Salir". Doble clic = abrir.

#### 13.9.11 Reproductor de grabaciones

Ventana 1100 × 700: vídeo arriba, barra de tiempo con marcas de eventos (conexión, transferencia, chat), velocidad 0.5×–4×, exportar a MP4.

### 13.10 Atajos de teclado (por defecto, editables)

| Acción | Windows/Linux | macOS |
|---|---|---|
| Enfocar barra de dirección | `Ctrl+L` | `⌘L` |
| Nueva conexión en pestaña | `Ctrl+T` | `⌘T` |
| Mostrar/ocultar toolbar de sesión | `Ctrl+Alt+T` | `⌃⌥T` |
| Pantalla completa | `Ctrl+Alt+Enter` / `F11` | `⌃⌘F` |
| Siguiente monitor remoto | `Ctrl+Alt+→` | `⌃⌥→` |
| Overlay de métricas | `Ctrl+Alt+M` | `⌃⌥M` |
| Ctrl+Alt+Supr remoto | `Ctrl+Alt+Fin` | `⌃⌥⌫` |
| Liberar captura de teclado/ratón | `Ctrl+Alt+Shift` (pulsar y soltar) | `⌃⌥⇧` |
| Desconectar | `Ctrl+Alt+F4` | `⌃⌥W` |
| Cambiar de pestaña de sesión | `Ctrl+Tab` | `⌃Tab` |

### 13.11 Textos y tono

- Español de España por defecto, tuteo, frases cortas y claras, sin tecnicismos en la UI principal (los técnicos van en "Ver detalles" y métricas).
- Botones con verbo: "Conectar", "Aceptar", "Rechazar", "Desconectar", "Confiar y conectar".
- Nunca culpar al usuario: "No se puede llegar a…" en vez de "Has escrito mal…".
- Todas las cadenas en `apps/desktop/src/i18n/{es,en}.json`; nada hardcodeado.

### 13.12 Accesibilidad

- Contraste mínimo 4.5:1 en texto normal y 3:1 en iconos/controles (verificar los tokens con un test automático que calcule contraste de las parejas principales).
- Navegación completa por teclado, orden lógico, `:focus-visible` siempre.
- `aria-label` en todos los botones de icono; anuncios `aria-live` para estado de conexión y toasts.
- No depender solo del color: los estados de conexión llevan icono + texto.
- Escalado de UI 90–150 % en Ajustes › General.

### 13.13 Responsive y DPI

- Breakpoints de la ventana principal: `< 1100 px` → sidebar colapsable a 72 px (solo iconos + ID compacto en tooltip); `< 960 px` no permitido (mínimo).
- Soporte HiDPI completo (125 %, 150 %, 200 %); iconos y logo en SVG.

### 13.14 Entregables de diseño que el agente debe producir

1. `tokens.css` + `tailwind.config.ts` + `theme.rs` (sección 13.7).
2. Fuentes empaquetadas y logo/iconos generados (sección 13.6).
3. Librería de componentes de 13.8 con página de catálogo `/_design` (solo en dev) mostrando cada componente en todos sus estados, en tema oscuro y claro.
4. Todas las pantallas de 13.9 implementadas con datos de ejemplo (modo `--demo` que rellena equipos ficticios para capturas).
5. Capturas de pantalla automáticas (Playwright sobre `pnpm dev` en modo demo) de cada pantalla en oscuro y claro → `docs/screenshots/` y en el README.
6. Test de contraste automático de los tokens.

---

## 14. Fases y tareas con pesos

> **Suma de pesos de fases = 100 %.** Dentro de cada fase, los pesos de tareas suman 100 % de la fase.
> Cada tarea tiene **criterios de aceptación (CA)**. Una tarea no está completa hasta que sus CA pasan.

### FASE 0 — Bootstrap del proyecto · **peso 3 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 0.1 | Crear workspace Cargo, `rust-toolchain.toml`, estructura de carpetas de la sección 7, `AGENTS.md` y workflows de la sección 0 | 15 | `cargo build --workspace` OK |
| 0.2 | App Tauri 2 + React + TS + Vite + Tailwind + shadcn en `apps/desktop` | 20 | `pnpm tauri dev` abre ventana vacía |
| 0.3 | `justfile`, `deny.toml`, `.editorconfig`, `.gitignore`, licencias | 10 | `just check` ejecuta fmt+clippy+deny |
| 0.4 | CI GitHub Actions (Windows, Linux, macOS): build + test + lint | 20 | CI verde en los 3 SO (si no hay repo remoto aún: workflows creados y validados con `act` o marcados ⚠ acción del usuario: crear repo en GitHub) |
| 0.5 | Docs iniciales: README, PROGRESS, DECISIONS, ARCHITECTURE (esqueleto) | 10 | archivos existen y enlazados |
| 0.6 | `td-common`: config TOML, rutas por SO, logging `tracing` a archivo rotativo | 10 | test de carga/guardado de config |
| 0.7 | Comprobar/instalar requisitos (sección 0.1), FFmpeg 7.x shared con headers en `third_party/ffmpeg`, `FFMPEG_DIR`, detectar GPU y encoders disponibles | 15 | `just doctor` lista versiones de toolchain, GPU y encoders HW disponibles |

### FASE 1 — Protocolo, transporte y autenticación · **peso 10 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 1.1 | `proto/taildesk.proto` completo + `td-proto` con prost | 10 | compila, tests de roundtrip |
| 1.2 | `td-crypto`: identidad Ed25519, almacén seguro por SO, ID de 9 dígitos, huella | 15 | tests; ID estable entre reinicios |
| 1.3 | `td-transport`: servidor/cliente quinn con certs autofirmados y verificador por huella | 20 | conexión loopback; huella incorrecta → rechazo |
| 1.4 | Canales lógicos (streams + datagramas) con prioridades | 15 | test: archivo grande no retrasa input (p99 < 5 ms en loopback) |
| 1.5 | Fragmentación/reensamblado de datagramas de vídeo + cabecera binaria | 10 | proptest con pérdida y desorden simulados |
| 1.6 | Handshake Hello/HelloAck + negociación de capacidades y versiones | 10 | test de incompatibilidad de versión |
| 1.7 | Auth interactiva + SPAKE2 desatendida + rate limiting + TOFU pinning | 15 | tests: contraseña buena/mala, bloqueo tras 5 fallos, cambio de huella detectado |
| 1.8 | `td-cli ping` y `td-cli bench-net` (throughput y RTT por datagramas) | 5 | funciona en loopback y entre 2 contenedores |

### FASE 2 — Captura de pantalla · **peso 10 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 2.1 | Trait `ScreenCapturer` + fuente sintética (`td-testkit`) para tests | 10 | tests usan la fuente sintética |
| 2.2 | Windows: DXGI Desktop Duplication (textura GPU, multi-monitor, cambios de modo, `ACCESS_LOST`) | 30 | test de integración en runner Windows de CI (captura ≥ 1 frame) |
| 2.3 | Windows: fallback WGC y GDI | 10 | selección automática con logs |
| 2.4 | Cursor separado (forma con caché + posición) en Windows | 10 | test unitario de caché de formas |
| 2.5 | Linux: X11 (XShm+XDamage) y Wayland (portal + PipeWire) | 20 | test X11 con Xvfb en CI |
| 2.6 | macOS: ScreenCaptureKit | 15 | compila y test en runner macOS (puede requerir permiso → marcar ⚠) |
| 2.7 | Detección de pantalla estática (sin cambios → sin frames) | 5 | test con fuente sintética |

### FASE 3 — Códec, render y primera sesión de vídeo · **peso 15 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 3.1 | Traits `VideoEncoder`/`VideoDecoder`, autodetección de HW con caché | 10 | `td-cli codecs` lista encoders disponibles |
| 3.2 | Encoder software `openh264` (siempre disponible) con ajustes low-latency | 10 | test: encode→decode de fuente sintética, PSNR > 35 dB |
| 3.3 | NVENC directo con entrada D3D11 (cero copias), intra-refresh, CBR VBV 1 frame | 15 | compila en CI Windows; ⚠ verificar en GPU NVIDIA |
| 3.4 | QSV y AMF vía FFmpeg con `hwdevice d3d11va`; VideoToolbox; VAAPI | 15 | compila en CI de cada SO; ⚠ hardware |
| 3.5 | Conversión BGRA→NV12 en GPU (D3D11 Video Processor o compute shader) | 10 | test de color con patrón conocido |
| 3.6 | Decoder HW (D3D11VA / VideoToolbox / VAAPI) + fallback software | 10 | decode de stream de prueba en CI |
| 3.7 | `td-render`: ventana winit + wgpu, shader NV12→RGB, present Mailbox/Immediate, escalados | 15 | screenshot test del render con frame conocido |
| 3.8 | **Hito: sesión de vídeo extremo a extremo** host→visor (`td-cli host` / `td-cli view`) | 10 | en loopback: ver escritorio en ventana; métricas en log |
| 3.9 | Overlay de métricas y timestamps por etapa (captura, encode, red, decode, render) | 5 | overlay visible; valores coherentes |

### FASE 4 — Entrada remota · **peso 8 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 4.1 | Captura de eventos en la ventana de sesión (ratón abs/rel, rueda HR, teclado por scancode) | 20 | tests de serialización |
| 4.2 | Inyección Windows (`SendInput` scancodes, multi-monitor virtual desk) | 25 | test en CI Windows inyectando y leyendo con hook |
| 4.3 | Inyección macOS (CGEvent) y Linux (XTest / libei / uinput) | 20 | compila; test X11 con Xvfb |
| 4.4 | Tabla de mapeo HID cruzada Win/Mac/Linux | 15 | tests exhaustivos de mapeo |
| 4.5 | Captura de atajos del sistema (hook LL), ReleaseAll al perder foco, modo ratón relativo | 15 | test unitario de ReleaseAll |
| 4.6 | Cursor local en el visor sincronizado con forma remota | 5 | sin doble cursor |

### FASE 5 — App de escritorio: sistema de diseño, UI principal, libreta y descubrimiento · **peso 10 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 5.0 | **Sistema de diseño** (sección 13.2–13.8): tokens.css, tailwind config, theme.rs, fuentes empaquetadas, logo e iconos de app/bandeja, librería de componentes y catálogo `/_design` | 10 | catálogo muestra todos los componentes en oscuro y claro; test de contraste en verde; lint sin colores fuera de tokens |
| 5.1 | Puente Tauri ↔ núcleo (comandos tipados, eventos de estado) | 12 | comandos con tipos TS generados (`tauri-specta` o similar) |
| 5.2 | Ventana principal (13.9.1): barra de título propia, sidebar, AddressBar, pestañas, DeviceCard/DeviceRow, estados vacíos | 15 | navegable, coincide con la especificación, tema claro/oscuro |
| 5.3 | `td-discovery`: Tailscale LocalAPI + probe + mDNS + happy eyeballs LAN/Tailscale | 18 | tests con mocks de LocalAPI; mDNS entre 2 contenedores |
| 5.4 | Libreta de direcciones, recientes (con miniatura), favoritos, alias, etiquetas, avatares | 12 | CRUD persistente |
| 5.5 | Pantalla "Conectando" + diálogos de huella (13.9.3), diálogo de petición entrante (13.9.5) e indicador de sesión activa (13.9.6) | 13 | flujo aceptar/rechazar end-to-end; textos exactos de 13.9.3 |
| 5.6 | Ventana de sesión: toolbar flotante, menús, overlay de métricas, estado de reconexión, pestañas (13.9.4) y atajos (13.10) | 10 | todos los menús de la tabla 13.9.4 presentes |
| 5.7 | i18n ES/EN con todas las cadenas en JSON (13.11) | 5 | cambio de idioma en caliente; grep sin cadenas hardcodeadas |
| 5.8 | Onboarding (13.9.2), bandeja del sistema (13.9.10), modo `--demo` y capturas automáticas a `docs/screenshots/` (13.14) | 5 | capturas de todas las pantallas en ambos temas |

### FASE 6 — Funciones de sesión · **peso 12 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 6.1 | Portapapeles texto + imagen bidireccional (con permiso) | 15 | test de sync con mocks |
| 6.2 | Portapapeles de archivos (CF_HDROP / NSPasteboard / uri-list) | 10 | ⚠ verificar en real |
| 6.3 | `td-files`: transferencia reanudable con hash, cola, pausa, cancelar | 25 | test: cortar a mitad y reanudar, hash correcto |
| 6.4 | Gestor de archivos de 2 paneles + drag & drop (13.9.7) | 15 | UI según especificación, diálogo de conflictos |
| 6.5 | Audio: captura loopback + Opus + reproducción + mute | 15 | test encode/decode Opus; ⚠ audio real |
| 6.6 | Chat dentro de la sesión (13.9.8) | 5 | mensajes en ambos sentidos, badge de no leídos |
| 6.7 | Multimonitor: selector, cambio en caliente, "ver todos" | 10 | cambio sin reconectar |
| 6.8 | Pizarra (overlay de dibujo visible en ambos lados) | 5 | trazos sincronizados |

### FASE 7 — Servicio del sistema y acceso desatendido · **peso 10 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 7.1 | `td-service` Windows (SCM): install/uninstall/start/stop, cuenta SYSTEM | 15 | test en CI Windows: instalar y arrancar servicio |
| 7.2 | `td-ipc` servicio↔agente↔UI (named pipe con ACL / UDS) | 15 | tests de IPC |
| 7.3 | Lanzar agente en sesión de usuario y en `winsta0\winlogon` (WTSQueryUserToken, CreateProcessAsUser), seguir cambios de escritorio (UAC, bloqueo, cambio de usuario) | 25 | ⚠ verificar en Windows real |
| 7.4 | Ctrl+Alt+Supr (`SendSAS` + política), bloquear, cerrar sesión | 10 | ⚠ real |
| 7.5 | Reiniciar y reconectar automáticamente (incluso en pantalla de login) | 10 | ⚠ real |
| 7.6 | Bloquear entrada local y modo privacidad (pantalla negra, experimental) | 10 | ⚠ real |
| 7.7 | Daemon systemd (Linux) y LaunchDaemon/LaunchAgent (macOS) | 15 | archivos de servicio + instrucciones |

### FASE 8 — Rendimiento: bitrate adaptativo y afinado · **peso 8 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 8.1 | `td-rate`: control adaptativo (sección 9.6) con ReceiverReport | 25 | simulación con `tc netem` en CI Linux: converge sin oscilar |
| 8.2 | FEC Reed-Solomon adaptativo + NACK con RTT bajo | 20 | test con 5 % de pérdida: sin congelaciones > 200 ms |
| 8.3 | Presets de calidad + personalizado + refinamiento en estático + 4:4:4 | 15 | cambio en caliente sin reconectar |
| 8.4 | Detección de ruta (LAN / Tailscale directo / DERP) y ajuste automático | 10 | mock de LocalAPI |
| 8.5 | Benchmark de latencia extremo a extremo (`td-cli latency`): el host pinta un patrón con timestamp, el visor lo detecta | 20 | informe en `docs/LATENCY.md` |
| 8.6 | Profiling y optimización (asignaciones en hot path = 0, pools de buffers) | 10 | criterion benchmarks sin regresiones |

### FASE 9 — Seguridad, ajustes, auditoría y grabación · **peso 6 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 9.1 | Pantalla de Ajustes completa (sección 13.9.9) | 25 | todos los ajustes persisten y se aplican |
| 9.2 | Perfiles de permisos, lista blanca, gestión de huellas de confianza, revocar tokens | 25 | tests |
| 9.3 | Escucha restringida a interfaces Tailscale/LAN | 15 | test: no escucha en IP pública |
| 9.4 | Registro de auditoría + exportar diagnóstico (zip de logs sin secretos) | 15 | archivo generado |
| 9.5 | Grabación de sesión `.tdrec` + reproductor (13.9.11) | 15 | grabar y reproducir 30 s |
| 9.6 | `docs/SECURITY.md` con modelo de amenazas | 5 | documento |

### FASE 10 — Empaquetado e instalación · **peso 4 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 10.1 | Instalador Windows (NSIS/MSI vía Tauri bundler) que instala servicio, reglas de firewall (UDP 47800 solo perfiles privados), política SAS | 35 | instalador generado en CI como artefacto |
| 10.2 | Modo portable Windows (un .exe sin instalar) | 15 | arranca sin admin |
| 10.3 | Linux: AppImage + .deb (con unit systemd y regla udev) | 20 | artefactos en CI |
| 10.4 | macOS: .dmg (firma/notarización documentadas, no bloqueantes) | 15 | artefacto en CI |
| 10.5 | Auto-actualizador firmado (desactivable) | 15 | configurado contra GitHub Releases |

### FASE 11 — Testing final, documentación y QA · **peso 4 %**
| ID | Tarea | Peso | CA |
|---|---|---|---|
| 11.1 | Tests de integración extremo a extremo en CI (sesión completa con fuente sintética) | 30 | CI verde |
| 11.2 | Cobertura ≥ 70 % en crates de lógica (no plataforma) | 15 | informe llvm-cov |
| 11.3 | `docs/` completos: ARCHITECTURE, PROTOCOL, TAILSCALE, LATENCY, MANUAL_TEST, README de usuario con capturas | 30 | revisados |
| 11.4 | Revisión final: clippy limpio, sin TODOs críticos, CHANGELOG, tag `v0.1.0` | 15 | release draft creado |
| 11.5 | Resumen final al usuario (sección 20) | 10 | enviado |

**Comprobación: 3 + 10 + 10 + 15 + 8 + 10 + 12 + 10 + 8 + 6 + 4 + 4 = 100 %** ✅

Hitos visibles:
- **~38 %** (fin Fase 3): ya se ve un escritorio remoto en una ventana.
- **~46 %** (fin Fase 4): ya se puede controlar → **MVP técnico**.
- **~56 %** (fin Fase 5): app usable con UI tipo AnyDesk.
- **~78 %** (fin Fase 7): paridad funcional con AnyDesk en Windows.
- **100 %**: versión 0.1.0 empaquetada y documentada.

---

## 15. Objetivos de rendimiento

| Escenario | Resolución | FPS | Latencia extremo a extremo objetivo (glass-to-glass) |
|---|---|---|---|
| LAN cableada gigabit, GPU en ambos | 1080p | 60 | **< 25 ms** (ideal < 16 ms) |
| LAN cableada, 1440p/4K | 1440p–4K | 60 | < 35 ms |
| LAN Wi-Fi 5/6 | 1080p | 60 | < 40 ms |
| Tailscale directo (misma ciudad, RTT ~10 ms) | 1080p | 60 | RTT/2 + < 20 ms |
| Tailscale vía DERP | 1080p | 30–60 | funcional, degradación suave |
| Sin GPU (openh264) | 1080p | 30–60 | < 50 ms en CPU moderna |

Presupuesto por etapa (1080p60, GPU):
- Captura: ≤ 2 ms · Conversión color: ≤ 1 ms · Encode: ≤ 4 ms · Red LAN: ≤ 1 ms · Decode: ≤ 3 ms · Render + present: ≤ 4 ms (+ refresco del monitor)

Otros:
- Uso de CPU del host en reposo (sin sesión): < 0.5 %. En sesión con NVENC: < 5 %.
- Memoria: < 150 MB por sesión.
- Pantalla estática: bitrate ≈ 0.
- Tiempo de conexión (clic → primera imagen) en LAN: < 1 s.
- Transferencia de archivos LAN gigabit: > 90 MB/s.

---

## 16. Testing y CI

- **Unit tests** en cada crate (`cargo nextest`).
- **Property tests** (`proptest`) para fragmentación, FEC, keymap y parsing de protocolo.
- **Integración**: `td-testkit` provee capturador sintético (patrón con contador de frame y timestamp) + inyector simulado → sesiones completas en loopback sin pantalla real.
- **Red simulada**: en Linux CI, `tc qdisc netem` con perfiles (LAN, 20 ms RTT, 50 ms + 2 % pérdida, 100 ms + 5 % pérdida, jitter) → verificar adaptación.
- **Render**: tests de snapshot con wgpu en modo offscreen (software adapter en CI).
- **Windows CI**: build, tests de DXGI con el escritorio del runner, instalación del servicio.
- **Benchmarks** `criterion` para encode sintético, fragmentación, conversión de color.
- **Frontend**: Vitest + Testing Library para componentes; Playwright opcional para flujos de la UI.
- **cargo deny** (licencias + advisories) en cada PR.

---

## 17. Empaquetado e instalación

- **Windows** (prioritario):
  - Instalador que: copia binarios a `C:\Program Files\TailDesk`, registra `td-service` (inicio automático), añade regla de firewall UDP 47800 **solo perfiles Privado/Dominio** y para la interfaz de Tailscale, configura `SoftwareSASGeneration`, crea acceso directo, registra protocolo `taildesk://` (para abrir conexiones desde enlaces).
  - Desinstalador limpio (para y elimina servicio, reglas y opcionalmente datos).
  - Versión portable: un único `.exe`, sin servicio, avisando de limitaciones.
- **Linux**: AppImage, `.deb`; unit `taildesk.service`; regla udev para uinput.
- **macOS**: `.dmg` universal; asistente para dar permisos de Grabación de pantalla y Accesibilidad.
- **Firmado**: documentar cómo firmar (certificado de código Windows, Apple Developer ID). No bloqueante para v0.1.0.

---

## 18. Entorno de Antigravity: qué se puede probar y qué no

El agente trabaja **en tu PC con Windows**, así que puede probar de verdad casi todo. Lo que falta es un **segundo equipo** y algunas acciones que necesitan a una persona.

### 18.1 Lo que el agente SÍ prueba en tu PC
- Compilación nativa Windows (MSVC), sin depender de CI.
- **Captura DXGI real** de tu escritorio y **encoder por hardware real** de tu GPU (NVENC / QuickSync / AMF según tengas). La tarea 3.1 detecta cuál hay y se registra en `DECISIONS.md`. Los encoders que tu GPU no tenga se compilan y se marcan ⚠.
- **Sesión completa en el mismo PC (loopback)**: `td-cli host` + `td-cli view --addr 127.0.0.1` y también contra **tu propia IP de Tailscale** (`100.x.y.z`) para pasar por la interfaz `tailscale0`.
  - Cuidado con el "efecto espejo": ver tu propia pantalla dentro de la ventana del visor. Para tests, usar `--monitor 2` si tienes dos monitores, o la **fuente sintética** (`--synthetic`) en el host.
  - Para pruebas de entrada en loopback, el host inyecta en una **ventana de prueba** propia (`td-cli input-sandbox`) en lugar de en todo el escritorio, para no "pelearse" con el ratón real.
- Benchmark de latencia real (`td-cli latency`) en loopback → resultados reales en `docs/LATENCY.md`.
- **UI**: `pnpm tauri dev` y además la UI en el navegador del agente (`http://localhost:1420` en modo `--demo`, con el backend simulado) para revisar visualmente cada pantalla y sacar capturas.
- CI en GitHub Actions igualmente (Linux/macOS los prueba CI; Windows en local + CI).

### 18.2 Lo que necesita al usuario (marcar "⚠ acción del usuario" y seguir)
| Qué | Por qué | Qué prepara el agente |
|---|---|---|
| Instalar el servicio Windows (`td-service`) | requiere PowerShell **como administrador** | `scripts\dev-install-service.ps1` y `scripts\dev-uninstall-service.ps1` |
| Probar UAC, pantalla de bloqueo, Ctrl+Alt+Supr, "reiniciar y reconectar" | necesita segundo equipo o una persona delante | pasos exactos en `docs/MANUAL_TEST.md` |
| Prueba entre dos PCs reales (LAN y Tailscale desde fuera) | solo hay un PC | instalador generado + checklist sección 19 |
| macOS / Linux con pantalla real | no están en tu PC | CI + ⚠ |
| Ejecutar con GPU de otra marca | hardware | ⚠ |

**Esto no cuenta como parar**: el agente lo deja preparado y sigue con la siguiente tarea.

### 18.3 Seguridad del PC durante el desarrollo
- El host de pruebas escucha solo en `127.0.0.1` y en la IP de Tailscale, nunca en todas las interfaces.
- Al terminar cada prueba el agente para los procesos que ha lanzado.
- No se instala el servicio de forma permanente durante el desarrollo; se usa el modo portable salvo en la Fase 7 (y ahí con los scripts de arriba).

---

## 19. Checklist de prueba manual

(El agente la copia a `docs/MANUAL_TEST.md`. Es para que el usuario la haga con 2 equipos reales.)

**Preparación**
- [ ] Tailscale instalado en ambos equipos, misma tailnet, MagicDNS activo.
- [ ] `tailscale ping <otro-equipo>` → "via direct".
- [ ] TailDesk instalado (versión instalador) en el host y en el visor.

**Conexión básica**
- [ ] El equipo remoto aparece solo en "Equipos en tu red".
- [ ] Conectar por ID, por nombre MagicDNS y por IP.
- [ ] Diálogo de aceptación en el host; aceptar → se ve la pantalla en < 1 s (LAN).
- [ ] Primera conexión muestra huella; segunda no la vuelve a pedir.

**Vídeo y control**
- [ ] Overlay de métricas: encoder HW correcto (NVENC/QSV/AMF), 60 FPS, RTT razonable.
- [ ] Mover el ratón se siente instantáneo; escribir texto en el Bloc de notas sin retraso perceptible.
- [ ] Ver un vídeo de YouTube en el host: fluido.
- [ ] Cambiar entre "Mejor velocidad / Equilibrado / Mejor calidad" en caliente.
- [ ] Multimonitor: cambiar de monitor y "ver todos".
- [ ] Teclado español: ñ, tildes, @, €, AltGr funcionan.

**Funciones**
- [ ] Copiar texto e imagen en ambos sentidos.
- [ ] Copiar archivos con Ctrl+C / Ctrl+V entre equipos.
- [ ] Transferir una carpeta de 5 GB; cortar la red a mitad y reanudar.
- [ ] Audio del host se oye en el visor.
- [ ] Chat.

**Desatendido y sistema (Windows)**
- [ ] Definir contraseña de acceso desatendido; conectar sin que nadie acepte.
- [ ] Contraseña incorrecta 5 veces → bloqueo temporal.
- [ ] Abrir algo como administrador en el host → se ve y se controla el diálogo UAC.
- [ ] Bloquear el host (Win+L) → se ve la pantalla de login y se puede escribir la contraseña.
- [ ] Ctrl+Alt+Supr desde la barra.
- [ ] "Reiniciar y reconectar" → vuelve a conectar solo tras el reinicio.

**Diseño**
- [ ] Tema oscuro, claro y "sistema" se ven bien en todas las pantallas.
- [ ] Escalado de Windows al 125 % y 150 %: nada borroso ni cortado.
- [ ] Todo se puede usar solo con teclado (Tab, Enter, Esc).
- [ ] La toolbar de sesión aparece al acercar el ratón arriba y se oculta sola.

**Red**
- [ ] Probar desde fuera de casa (datos móviles con el portátil) por Tailscale.
- [ ] Forzar DERP (bloquear UDP) → aviso en la UI y sigue funcionando.

---

## 20. Plantilla del resumen final

Al llegar al 100 %, el agente envía (workflow `/resumen-final`) **exactamente** este formato:

```
# ✅ TailDesk v0.1.0 — Resumen final

## Qué hemos montado
(3-5 frases: qué es, cómo funciona, para qué sirve)

## Funcionalidades terminadas
| Función | Windows | Linux | macOS | Estado |
|---|---|---|---|---|
| ... | ✅ | ✅ | ⚠ | ... |

## Diseño
(capturas de docs/screenshots/ enlazadas, tema oscuro y claro)

## Arquitectura en 1 minuto
(diagrama corto + lista de crates y qué hace cada uno)

## Rendimiento medido
(tabla con resultados de td-cli latency y bench en CI/loopback; indicar qué falta medir en hardware real)

## Decisiones importantes tomadas
(las 5-10 más relevantes de DECISIONS.md, con su motivo)

## ⚠ Pendiente de verificar en hardware real
(lista exacta + qué prueba de docs/MANUAL_TEST.md lo cubre)

## Problemas conocidos / limitaciones
(lista honesta)

## Cómo instalarlo y usarlo (pasos)
1. ...
2. ...

## Cómo desarrollar / compilar
(comandos just)

## Próximos pasos recomendados
(visor Android, tsnet embebido, impresión remota, etc.)

## Estadísticas
- Commits: N · Líneas Rust: N · Líneas TS: N · Tests: N (N pasando) · Cobertura: N %
- Enlace al repositorio y al release draft
```

---

## 21. Glosario

- **QUIC**: protocolo de transporte sobre UDP con múltiples streams y datagramas; base de HTTP/3.
- **Datagrama no fiable**: paquete que, si se pierde, no se reenvía; ideal para vídeo en tiempo real.
- **Tailscale**: VPN mesh basada en WireGuard; conecta tus equipos directamente (P2P) estén donde estén.
- **DERP**: servidores relay de Tailscale que se usan cuando no hay conexión directa (más latencia).
- **MagicDNS**: nombres tipo `pc-casa` para tus equipos de Tailscale.
- **DXGI Desktop Duplication**: API de Windows para capturar la pantalla directamente en la GPU.
- **NVENC / QSV / AMF**: codificadores de vídeo por hardware de NVIDIA / Intel / AMD.
- **Intra-refresh**: técnica que refresca la imagen por franjas en lugar de enviar keyframes enormes → bitrate estable y menos latencia.
- **VBV**: buffer de control de bitrate; pequeño = menos latencia.
- **FEC**: corrección de errores hacia delante; paquetes extra que permiten reconstruir los perdidos sin reenviar.
- **PAKE / SPAKE2**: autenticación con contraseña sin enviar la contraseña.
- **TOFU**: "confiar la primera vez" y fijar la huella del equipo para siempre.
- **Glass-to-glass**: latencia total desde que algo cambia en la pantalla del host hasta que se ve en la del visor.

---

*Fin del plan. Agente: empieza por la Fase 0 y no pares hasta el 100 %.*
