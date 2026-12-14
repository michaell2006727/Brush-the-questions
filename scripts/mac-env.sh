#!/usr/bin/env bash
# Source this file from a terminal: source scripts/mac-env.sh
if [ -n "${BASH_VERSION:-}" ]; then
    BRUSH_ENV_SCRIPT="${BASH_SOURCE[0]}"
elif [ -n "${ZSH_VERSION:-}" ]; then
    BRUSH_ENV_SCRIPT="${(%):-%x}"
else
    echo '请使用 bash 或 zsh 加载 mac-env.sh' >&2
    return 1
fi
BRUSH_PROJECT_ROOT="$(cd "$(dirname "$BRUSH_ENV_SCRIPT")/.." && pwd)"
unset BRUSH_ENV_SCRIPT
export BRUSH_PROJECT_ROOT
export PATH="$BRUSH_PROJECT_ROOT/scripts/mac-tools:/opt/homebrew/opt/node@24/bin:$HOME/.local/share/brush-tools/node_modules/.bin:/opt/homebrew/bin:$HOME/.cargo/bin:/opt/homebrew/Library/Homebrew/vendor/portable-ruby/current/bin:$HOME/.gem/ruby/4.0.0/bin:$BRUSH_PROJECT_ROOT/build/mac-tools/xcodegen/xcodegen/bin:$PATH"
export COCOAPODS_DISABLE_STATS=true
export COCOAPODS_SKIP_UPDATE_MESSAGE=true
export RUSTUP_TOOLCHAIN=1.99.1
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
if [ -f "$BRUSH_PROJECT_ROOT/config/ios.local.env" ]; then
    source "$BRUSH_PROJECT_ROOT/config/ios.local.env"
fi
