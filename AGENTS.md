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
