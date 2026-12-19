#!/bin/sh
# 编译 vendor/m1ddc（含 hex VCP 补丁），把产物放进 app/src-tauri/bin/，
# 供 Tauri 打包为应用资源（Contents/Resources/bin/m1ddc）。
# 非 macOS 平台跳过（Windows 端走 Win32 dxva2，不需要 m1ddc）。
set -e

if [ "$(uname -s)" != "Darwin" ]; then
  echo "build-m1ddc: non-macOS platform, skipped"
  exit 0
fi

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
sh "$ROOT/scripts/build-app-icons.sh"
make -C "$ROOT/vendor/m1ddc" binary
mkdir -p "$ROOT/app/src-tauri/bin"
cp "$ROOT/vendor/m1ddc/m1ddc" "$ROOT/app/src-tauri/bin/m1ddc"
chmod 755 "$ROOT/app/src-tauri/bin/m1ddc"
echo "build-m1ddc: -> $ROOT/app/src-tauri/bin/m1ddc"

xcrun clang -Wall -Wextra -Werror -fmodules -fobjc-arc \
  -framework Foundation -framework CoreGraphics -framework IOKit \
  "$ROOT/scripts/display-info.m" -o "$ROOT/app/src-tauri/bin/display-info"
echo "build-m1ddc: -> $ROOT/app/src-tauri/bin/display-info"
