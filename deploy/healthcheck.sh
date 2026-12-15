#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ -f "${SCRIPT_DIR}/.env" ]]; then
  # shellcheck disable=SC1091
  source "${SCRIPT_DIR}/.env"
fi
DOMAIN="${DOMAIN:-localhost:8080}"
SCHEME="https"
if [[ "${DOMAIN}" == localhost* ]]; then
  SCHEME="http"
fi
echo "Checking signaling /health at ${SCHEME}://${DOMAIN}/health ..."
curl -fsS "${SCHEME}://${DOMAIN}/health"
echo ""
echo "Checking Docker containers ..."
docker compose -f "${SCRIPT_DIR}/docker-compose.yml" ps 2>/dev/null || docker compose -f "${SCRIPT_DIR}/docker-compose.dev.yml" ps
