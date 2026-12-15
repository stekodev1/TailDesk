#!/usr/bin/env bash
# Idempotent production installer for TailDesk Signal + coturn + Caddy on Ubuntu 24.04 LTS (OVH VPS)
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo "Run as root: sudo ./deploy/install.sh taildesk.example.com" >&2
  exit 1
fi

DOMAIN="${1:-}"
if [[ -z "${DOMAIN}" ]]; then
  read -rp "Domain for TailDesk server (e.g. taildesk.example.com): " DOMAIN
fi
if [[ -z "${DOMAIN}" ]]; then
  echo "Domain is required." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${SCRIPT_DIR}/.env"
DATA_DIR="${SCRIPT_DIR}/data"
mkdir -p "${DATA_DIR}/signal" "${DATA_DIR}/caddy-data" "${DATA_DIR}/caddy-config"

echo "[1/6] Updating Ubuntu packages & enabling security updates..."
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq ca-certificates curl gnupg ufw fail2ban unattended-upgrades openssl

echo "[2/6] Installing Docker & Compose plugin if needed..."
if ! command -v docker >/dev/null 2>&1; then
  curl -fsSL https://get.docker.com | sh
fi
systemctl enable --now docker

echo "[3/6] Configuring UFW firewall..."
ufw allow 22/tcp
ufw allow 80/tcp
ufw allow 443/tcp
ufw allow 3478/tcp
ufw allow 3478/udp
ufw allow 5349/tcp
ufw allow 49160:49400/udp
ufw --force enable

echo "[4/6] Generating secrets & deploy/.env (chmod 600)..."
PUBLIC_IP="$(curl -fsS https://api.ipify.org || hostname -I | awk '{print $1}')"
if [[ -f "${ENV_FILE}" ]]; then
  # shellcheck disable=SC1090
  source "${ENV_FILE}"
fi
TURN_SECRET="${TURN_SECRET:-$(openssl rand -hex 32)}"
METRICS_TOKEN="${METRICS_TOKEN:-$(openssl rand -hex 24)}"

cat > "${ENV_FILE}" <<EOF
DOMAIN=${DOMAIN}
PUBLIC_IP=${PUBLIC_IP}
TURN_SECRET=${TURN_SECRET}
METRICS_TOKEN=${METRICS_TOKEN}
EOF
chmod 600 "${ENV_FILE}"

echo "[5/6] Rendering coturn turnserver.conf..."
sed \
  -e "s|__DOMAIN__|${DOMAIN}|g" \
  -e "s|__PUBLIC_IP__|${PUBLIC_IP}|g" \
  -e "s|__TURN_SECRET__|${TURN_SECRET}|g" \
  "${SCRIPT_DIR}/coturn/turnserver.conf.template" > "${DATA_DIR}/turnserver.conf"
chmod 600 "${DATA_DIR}/turnserver.conf"

echo "[6/6] Starting TailDesk stack with Docker Compose..."
cd "${SCRIPT_DIR}"
docker compose --env-file "${ENV_FILE}" up -d --build

echo "Waiting for /health..."
for _ in $(seq 1 20); do
  if curl -fsS "https://${DOMAIN}/health" >/dev/null 2>&1 || curl -fsS "http://127.0.0.1:8080/health" >/dev/null 2>&1; then
    break
  fi
  sleep 2
done

echo ""
echo "=========================================================="
echo " TailDesk Server Ready!"
echo "   TAILDESK_SERVER_HOST = ${DOMAIN}"
echo "   PUBLIC_IP            = ${PUBLIC_IP}"
echo "   Health URL           = https://${DOMAIN}/health"
echo "=========================================================="
