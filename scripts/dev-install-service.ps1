# Instala el servicio Windows TailDesk (requiere PowerShell como Administrador) — Sección 18.2 / Tarea 7.1 & 7.4
#Requires -RunAsAdministrator
$ErrorActionPreference = "Stop"

$exe = Resolve-Path (Join-Path $PSScriptRoot "..\target\release\td-service.exe")
Write-Host "Instalando servicio TailDeskService -> $exe" -ForegroundColor Cyan

sc.exe create TailDeskService binPath= "`"$exe`" run" start= auto DisplayName= "TailDesk Remote Desktop Service"
sc.exe description TailDeskService "Servicio del sistema TailDesk para acceso desatendido, UAC y Ctrl+Alt+Supr."

# Regla de firewall UDP 47800 solo en perfiles Privado y Dominio
New-NetFirewallRule -DisplayName "TailDesk QUIC (UDP 47800)" -Direction Inbound -Protocol UDP -LocalPort 47800 -Profile Private,Domain -Action Allow -ErrorAction SilentlyContinue | Out-Null

# Habilitar SoftwareSASGeneration para SendSAS (Ctrl+Alt+Supr desde servicio)
Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" -Name "SoftwareSASGeneration" -Value 3 -Type DWord

sc.exe start TailDeskService
Write-Host "TailDeskService instalado y arrancado." -ForegroundColor Green
