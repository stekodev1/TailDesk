# Genera el ejecutable portable de TailDesk para Windows (con frontend embebido, sin localhost) — Tarea 10.2
$ErrorActionPreference = "Stop"

Push-Location (Join-Path $PSScriptRoot "..")
try {
    pnpm.cmd -C apps/desktop tauri build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }
    cargo build --release -p td-cli -p td-service -p td-agent
    if ($LASTEXITCODE -ne 0) { throw "cargo build bins failed" }
    $outDir = "dist\portable-windows-x64"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    Copy-Item "target\release\taildesk-desktop.exe" "$outDir\TailDesk-Portable.exe" -Force
    Copy-Item "target\release\td-cli.exe" "$outDir\td-cli.exe" -Force
    Write-Host "Build portable generado en $outDir (frontend embebido)" -ForegroundColor Green
} finally {
    Pop-Location
}
