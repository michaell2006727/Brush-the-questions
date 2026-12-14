#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/mac-env.sh"
cd "$BRUSH_PROJECT_ROOT"
: "${APPLE_DEVELOPMENT_TEAM:?请在 config/ios.local.env 中设置 APPLE_DEVELOPMENT_TEAM}"
test "$(pnpm --version)" = 10.34.9
pnpm install --frozen-lockfile
pnpm build
pnpm tauri ios init --ci --skip-targets-install
python3 scripts/prepare-ios.py
pnpm tauri ios build --debug "$@"
