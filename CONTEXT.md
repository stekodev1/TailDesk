# CONTEXT.md — TailDesk

- **Proyecto:** TailDesk — Escritorio remoto de ultra-baja latencia tipo AnyDesk sobre LAN y Tailscale, sin servidores centrales.
- **Stack:** Rust (workspace 18 crates + 3 bins: `quinn`, `tokio`, `prost`, `wgpu`, `winit`, `windows`) + Tauri 2 + React + TypeScript + Vite + Tailwind CSS + pnpm (`pnpm.cmd` en Windows).
- **Comandos clave:** `just check` (fmt+clippy+deny), `just test` (nextest), `just ui-check` (lint+typecheck), `just dev` (Tauri dev), `just doctor` (toolchain+GPU).
- **Rutas críticas:**
  - `docs/PLAN.md` (especificación única fuente de verdad), `PROGRESS.md`, `DECISIONS.md`, `AGENTS.md`
  - `crates/td-*` (núcleo Rust), `bins/td-{service,agent,cli}`
  - `apps/desktop/` (UI Tauri 2 + React + tokens de diseño sección 13)
  - `proto/taildesk.proto`, `scripts/`, `.github/workflows/ci.yml`
- **Convenciones y Foco actual:**
  - 100% autónomo; decisiones en `DECISIONS.md`; progreso en `PROGRESS.md` y chat según sección 2.
  - Diseño sección 13 vinculante (solo tokens CSS/Tailwind). Sin GPL/AGPL (`cargo deny`).
  - Foco actual: v0.1.0 completada al 100 % (todas las fases 0–11 verificadas y etiquetadas).
