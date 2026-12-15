#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BACKUP_DIR="${1:-${SCRIPT_DIR}/backups}"
mkdir -p "${BACKUP_DIR}"
STAMP="$(date +%Y%m%d-%H%M%S)"
OUT="${BACKUP_DIR}/taildesk-backup-${STAMP}.tar.gz"
tar -czf "${OUT}" -C "${SCRIPT_DIR}" .env data/signal
chmod 600 "${OUT}"
echo "Backup created: ${OUT}"
echo "Download locally with: scp root@<VPS_IP>:${OUT} ."
