#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$ROOT"

if ! command -v docker >/dev/null 2>&1; then
  echo "docker is required" >&2
  exit 1
fi

if docker compose version >/dev/null 2>&1; then
  docker compose -f infra/docker-compose.pg17.yml up -d postgres17
else
  docker-compose -f infra/docker-compose.pg17.yml up -d postgres17
fi

echo "PostgreSQL 17 should be available on 127.0.0.1:55432"
