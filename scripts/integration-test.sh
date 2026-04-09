#!/usr/bin/env bash
set -euo pipefail

echo "==> Starting test services..."
docker compose -f docker-compose.test.yml up -d --wait

echo "==> Running integration tests (SurrealDB)..."
SURREAL_URL=ws://localhost:8001/rpc \
  DATABASE_URL=postgres://mempalace:mempalace@localhost:5433/mempalace_test \
  cargo test --features integration -- --nocapture

echo "==> Tearing down test services..."
docker compose -f docker-compose.test.yml down -v

echo "==> Integration tests PASSED"
