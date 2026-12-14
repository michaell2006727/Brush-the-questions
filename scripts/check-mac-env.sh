#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/mac-env.sh"
cd "$BRUSH_PROJECT_ROOT"
test "$(uname -s)" = Darwin
xcodebuild -version
node --version
test "$(pnpm --version)" = 10.34.9
cargo --version
rustup target list --installed
xcodegen --version
pod --version
idevice_id --version
if [ -x build/mac-venv/bin/python ]; then
    build/mac-venv/bin/python -c 'import docx, openpyxl, xlrd, pypdf, pypdfium2, PIL, defusedxml, rapidocr_onnxruntime; print("文档解析依赖可导入")'
fi
security find-identity -v -p codesigning
xcrun devicectl list devices
