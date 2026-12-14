# Descarga FFmpeg 7.x/8.x LGPL shared (headers + .lib + .dll) en third_party/ffmpeg
$ErrorActionPreference = "Stop"

$targetDir = Join-Path $PSScriptRoot "..\third_party\ffmpeg"
if (Test-Path (Join-Path $targetDir "include\libavcodec\avcodec.h")) {
    Write-Host "FFmpeg shared dev ya existe en $targetDir" -ForegroundColor Green
    exit 0
}

Write-Host "Consultando ultimo release de BtbN/FFmpeg-Builds..." -ForegroundColor Cyan
$release = Invoke-RestMethod -Uri "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/tags/latest" -Headers @{ "User-Agent" = "TailDesk-Setup" }
$asset = $release.assets | Where-Object { $_.name -match 'ffmpeg-n7\.\d+-latest-win64-lgpl-shared-7\.\d+\.zip$' } | Select-Object -First 1
if (-not $asset) {
    $asset = $release.assets | Where-Object { $_.name -match 'win64-lgpl-shared.*\.zip$' } | Select-Object -First 1
}
if (-not $asset) {
    throw "No se encontro un build win64-lgpl-shared en BtbN/FFmpeg-Builds"
}

$url = $asset.browser_download_url
$zipPath = Join-Path $env:TEMP $asset.name

$ProgressPreference = 'SilentlyContinue'
Write-Host "Descargando $($asset.name) ..." -ForegroundColor Cyan
curl.exe -L --fail --silent --show-error -o $zipPath $url
if ($LASTEXITCODE -ne 0) { throw "Error descargando FFmpeg desde $url" }

$extractTmp = Join-Path $env:TEMP "ffmpeg-lgpl-extract"
if (Test-Path $extractTmp) { Remove-Item -Recurse -Force $extractTmp }
Expand-Archive -Path $zipPath -DestinationPath $extractTmp -Force

$inner = Get-ChildItem $extractTmp -Directory | Select-Object -First 1
New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
Copy-Item -Path (Join-Path $inner.FullName "*") -Destination $targetDir -Recurse -Force

Remove-Item -Force $zipPath
Remove-Item -Recurse -Force $extractTmp
Write-Host "FFmpeg LGPL shared instalado en $targetDir" -ForegroundColor Green
Write-Host "Exporta FFMPEG_DIR=$targetDir antes de compilar con ffmpeg-next." -ForegroundColor Yellow
