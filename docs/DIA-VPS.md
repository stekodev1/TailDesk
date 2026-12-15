# Checklist del "Día VPS" — Despliegue en OVH (Ubuntu 24.04 LTS)

Esta guía despliega tu servidor propio de señalización (`taildesk-signal`) + `coturn` (STUN/TURN) + `Caddy` (TLS automático) en menos de 5 minutos.

## Requisitos previos
- VPS-1 de OVH (2 vCores, 4 GB RAM, tráfico ilimitado) con **Ubuntu 24.04 LTS** en Europa.
- Registro DNS tipo **A** apuntando tu subdominio (por ejemplo `taildesk.tudominio.es`) a la IP pública del VPS.

## Pasos
1. **Conéctate por SSH al VPS y clona el repositorio:**
   ```bash
   ssh ubuntu@<IP_DEL_VPS>
   git clone https://github.com/stekodev1/TailDesk.git
   cd TailDesk
   ```
2. **Ejecuta el instalador idempotente:**
   ```bash
   sudo ./deploy/install.sh taildesk.tudominio.es
   ```
   El script configura `ufw` (puertos `22`, `80`, `443`, `3478/tcp+udp`, `5349/tcp`, `49160-49400/udp`), instala Docker, genera `TURN_SECRET` y `METRICS_TOKEN` en `deploy/.env` (permisos `600`), renderiza `turnserver.conf` bloqueando IPs privadas, levanta Docker Compose y verifica `/health`.
3. **Configura los Secrets en GitHub (`Settings → Secrets and variables → Actions`):**
   - `TAILDESK_SERVER_HOST`: `taildesk.tudominio.es`
   - `TAILDESK_SERVER_PUBKEY`: la clave pública impresa por el script (o generada en el servidor)
4. **Lanza una Release oficial (`v1.0.0`):**
   ```bash
   git tag -a v1.0.0 -m "TailDesk v1.0.0"
   git push origin v1.0.0
   ```
   GitHub Actions compilará los instaladores Windows (`.exe`/`.msi`) y macOS (`.dmg`) con tu servidor ya preconfigurado.
5. **Comprobación de salud y mantenimiento:**
   - Salud: `sudo ./deploy/healthcheck.sh`
   - Actualizar sin perder datos: `sudo ./deploy/update.sh`
   - Copia de seguridad: `sudo ./deploy/backup.sh`
