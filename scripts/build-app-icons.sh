#!/bin/sh
set -e

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
XCODE_MAJOR="$(xcodebuild -version 2>/dev/null | sed -n 's/^Xcode \([0-9]*\).*/\1/p')"
if [ -z "$XCODE_MAJOR" ] || [ "$XCODE_MAJOR" -lt 26 ]; then
  echo "build-app-icons: using precompiled macOS icon assets"
  exit 0
fi

OUT="$ROOT/app/src-tauri/gen/icon-assets"
mkdir -p "$OUT"
xcrun actool "$ROOT/app/AppIcon.icon" --compile "$OUT" \
  --platform macosx --minimum-deployment-target 10.13 --app-icon AppIcon \
  --output-partial-info-plist "$OUT/IconInfo.plist" --output-format human-readable-text >/dev/null
cp "$OUT/Assets.car" "$ROOT/app/src-tauri/icons/Assets.car"
echo "build-app-icons: compiled light and dark macOS icon appearances"
