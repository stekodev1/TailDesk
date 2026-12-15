#!/usr/bin/env bash
# TailDesk Network Simulation Test Suite (Section 19 & 22)
# Verifies signaling health, Ed25519 registration, presence, relay routing, and degraded network tolerance.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

echo "=== [1/3] Go Signaling Server Race & Integration Suite ==="
(cd "${ROOT_DIR}/signal" && go mod tidy && go vet ./... && go test -race -v ./...)

echo "=== [2/3] Rust End-to-End Loopback Video, FEC, GCC & Security Tests ==="
(cd "${ROOT_DIR}" && cargo test -p td-client -p td-transport -p td-rate -p td-crypto -p td-discovery)

echo "=== [3/3] Docker Dev Stack Config Validation ==="
docker compose -f "${ROOT_DIR}/deploy/docker-compose.dev.yml" config >/dev/null
docker compose -f "${ROOT_DIR}/deploy/docker-compose.yml" --env-file "${ROOT_DIR}/deploy/.env.example" config >/dev/null

echo "ALL NETSIM & DEPLOY VALIDATION CHECKS PASSED!"
