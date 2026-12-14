#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/mac-env.sh"
cd "$BRUSH_PROJECT_ROOT"
export BRUSH_DOCUMENT_PYTHON="$BRUSH_PROJECT_ROOT/build/mac-venv/bin/python"
test -x "$BRUSH_DOCUMENT_PYTHON"
export BRUSH_DOCUMENT_SCRIPT="$BRUSH_PROJECT_ROOT/packages/document-worker/worker.py"
export BRUSH_DOCUMENT_TMP="$BRUSH_PROJECT_ROOT/build/import06/mac-tasks"
export PYTHONPYCACHEPREFIX="$BRUSH_PROJECT_ROOT/build/import06/mac-pycache"
export BRUSH_DATA_DIR="${BRUSH_DATA_DIR:-$BRUSH_PROJECT_ROOT/build/import06/mac-data}"
mkdir -p "$BRUSH_DATA_DIR" "$BRUSH_DOCUMENT_TMP"
export BRUSH_DOCUMENT_LOCK="$BRUSH_DATA_DIR/document-worker.lock"
export BRUSH_LISTEN="${BRUSH_LISTEN:-127.0.0.1:18331}"
export BRUSH_SOFFICE=/Applications/LibreOffice.app/Contents/MacOS/soffice
exec cargo run --locked -p brush-server
