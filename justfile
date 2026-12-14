set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# Mostrar recetas disponibles
default:
    @just --list

# Comprobar formato, clippy y licencias/advisories
check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo deny check

# Formatear todo el workspace
fmt:
    cargo fmt --all

# Ejecutar tests del workspace con nextest
test:
    cargo nextest run --workspace

# Comprobar frontend (lint + typecheck + test)
ui-check:
    pnpm.cmd -C apps/desktop lint
    pnpm.cmd -C apps/desktop typecheck

# Arrancar app de escritorio en desarrollo
dev:
    pnpm.cmd -C apps/desktop tauri dev

# Compilar bundle de escritorio
bundle:
    pnpm.cmd -C apps/desktop tauri build

# Diagnóstico de entorno: toolchain, GPU, FFmpeg y encoders HW
doctor:
    @powershell -ExecutionPolicy Bypass -File scripts/doctor.ps1
