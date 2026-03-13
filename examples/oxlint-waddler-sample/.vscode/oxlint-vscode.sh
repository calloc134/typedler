#!/usr/bin/env sh

set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
SAMPLE_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
OXLINT_BIN="$SAMPLE_ROOT/node_modules/.bin/oxlint"

if [ ! -x "$OXLINT_BIN" ]; then
  echo "missing local oxlint binary at $OXLINT_BIN; run npm install in examples/oxlint-waddler-sample first" >&2
  exit 127
fi

exec "$OXLINT_BIN" --threads 1 "$@"
