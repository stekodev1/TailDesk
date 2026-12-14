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
