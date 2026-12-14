# TailDesk environment doctor (Task 0.7)
$ErrorActionPreference = "Continue"

Write-Host "=== TailDesk Doctor ===" -ForegroundColor Cyan
Write-Host ""

Write-Host "[Toolchain]" -ForegroundColor Yellow
$checks = @(
    @{ Name = "git"; Cmd = { git --version } },
    @{ Name = "rustc"; Cmd = { rustc --version } },
    @{ Name = "cargo"; Cmd = { cargo --version } },
    @{ Name = "node"; Cmd = { node --version } },
    @{ Name = "pnpm"; Cmd = { pnpm.cmd --version } },
    @{ Name = "just"; Cmd = { just --version } },
    @{ Name = "cargo-deny"; Cmd = { cargo deny --version } },
    @{ Name = "cargo-nextest"; Cmd = { (cargo nextest --version)[0] } },
    @{ Name = "protoc"; Cmd = { protoc --version } },
    @{ Name = "clang"; Cmd = { (clang --version)[0] } },
    @{ Name = "tailscale"; Cmd = { (tailscale version)[0] } },
    @{ Name = "ffmpeg"; Cmd = { (ffmpeg -version)[0] } }
)

foreach ($c in $checks) {
    try {
        $out = & $c.Cmd 2>$null
        if ($LASTEXITCODE -eq 0 -and $out) {
            Write-Host ("  [OK]   {0,-14} {1}" -f $c.Name, ($out -join " ")) -ForegroundColor Green
        } else {
            Write-Host ("  [WARN] {0,-14} no encontrado en PATH" -f $c.Name) -ForegroundColor DarkYellow
        }
    } catch {
        Write-Host ("  [WARN] {0,-14} no encontrado en PATH" -f $c.Name) -ForegroundColor DarkYellow
    }
}

Write-Host ""
Write-Host "[FFmpeg Dev Headers (FFMPEG_DIR)]" -ForegroundColor Yellow
$ffmpegDir = if ($env:FFMPEG_DIR) { $env:FFMPEG_DIR } else { Join-Path $PSScriptRoot "..\third_party\ffmpeg" }
$hasInclude = Test-Path (Join-Path $ffmpegDir "include\libavcodec\avcodec.h")
$hasLib = Test-Path (Join-Path $ffmpegDir "lib\avcodec.lib")
if ($hasInclude -and $hasLib) {
    Write-Host "  [OK]   FFMPEG_DIR = $ffmpegDir (headers + .lib listos)" -ForegroundColor Green
} else {
    Write-Host "  [WARN] FFMPEG_DIR = $ffmpegDir (faltan headers/.lib; ejecuta scripts/setup-ffmpeg.ps1)" -ForegroundColor DarkYellow
}

Write-Host ""
Write-Host "[GPU]" -ForegroundColor Yellow
Get-CimInstance Win32_VideoController | ForEach-Object {
    $vramGb = [math]::Round($_.AdapterRAM / 1GB, 2)
    Write-Host ("  GPU: {0} (Driver {1}, ~{2} GB)" -f $_.Name, $_.DriverVersion, $vramGb) -ForegroundColor Cyan
}

Write-Host ""
Write-Host "[Encoders HW disponibles en FFmpeg]" -ForegroundColor Yellow
if (Get-Command ffmpeg -ErrorAction SilentlyContinue) {
    $hwEncoders = ffmpeg -hide_banner -encoders 2>$null | Select-String -Pattern '\b(h264|hevc|av1)_(nvenc|qsv|amf)\b'
    foreach ($line in $hwEncoders) {
        Write-Host ("  {0}" -f $line.Line.Trim())
    }
    Write-Host ""
    Write-Host "[Prueba rapida NVENC H.264]" -ForegroundColor Yellow
    $null = ffmpeg -hide_banner -loglevel error -f lavfi -i testsrc=duration=0.1:size=320x240:rate=30 -c:v h264_nvenc -preset p1 -tune ull -f null - 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  [OK]   h264_nvenc operativo en hardware real" -ForegroundColor Green
    } else {
        Write-Host "  [WARN] h264_nvenc fallo prueba rapida" -ForegroundColor DarkYellow
    }
    $null = ffmpeg -hide_banner -loglevel error -f lavfi -i testsrc=duration=0.1:size=320x240:rate=30 -c:v hevc_nvenc -preset p1 -tune ull -f null - 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  [OK]   hevc_nvenc operativo en hardware real" -ForegroundColor Green
    } else {
        Write-Host "  [WARN] hevc_nvenc fallo prueba rapida" -ForegroundColor DarkYellow
    }
    $null = ffmpeg -hide_banner -loglevel error -f lavfi -i testsrc=duration=0.1:size=320x240:rate=30 -c:v av1_nvenc -preset p1 -tune ull -f null - 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  [OK]   av1_nvenc operativo en hardware real" -ForegroundColor Green
    } else {
        Write-Host "  [WARN] av1_nvenc fallo prueba rapida" -ForegroundColor DarkYellow
    }
}
