# Desinstala el servicio Windows TailDesk y la regla de firewall (requiere PowerShell como Administrador)
#Requires -RunAsAdministrator
$ErrorActionPreference = "Continue"

sc.exe stop TailDeskService | Out-Null
sc.exe delete TailDeskService | Out-Null
Remove-NetFirewallRule -DisplayName "TailDesk QUIC (UDP 47800)" -ErrorAction SilentlyContinue
Write-Host "TailDeskService y reglas de firewall eliminados." -ForegroundColor Green
