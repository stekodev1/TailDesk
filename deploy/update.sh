#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_DIR}"
git pull --ff-only
cd "${SCRIPT_DIR}"
docker compose --env-file .env up -d --build
docker compose --env-file .env ps
