#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

APP_NAME="Aria"
BUNDLE_ID="com.aria.music"
VERSION="${1:-1.6.3}"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/${APP_NAME}.app"
DMG_PATH="$DIST_DIR/${APP_NAME}-${VERSION}-macOS.dmg"

ARCH="${MACOS_ARCH:-arm64}"
BUILD_ARGS=(-c release --arch "${ARCH}")
SDK_VERSION="26.5"
if [[ "$(xcode-select -p 2>/dev/null || true)" == "/Library/Developer/CommandLineTools" ]] && [[ -d "/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk" ]]; then
  export SDKROOT="/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk"
  BUILD_ARGS+=(--build-system native)
  # Ensure LC_BUILD_VERSION stamps SDK 26.5 instead of falling back to minos 14.0,
  # so macOS 26/27 enables native Liquid Glass sidebar, toolbar capsules, and traffic lights.
  BUILD_ARGS+=(-Xlinker -platform_version -Xlinker macos -Xlinker 14.0 -Xlinker "${SDK_VERSION}")
fi

echo "Building AriaMac (release, arch=${ARCH})..."
swift build "${BUILD_ARGS[@]}"

BIN_PATH="$(swift build "${BUILD_ARGS[@]}" --show-bin-path)/AriaMac"
if [[ ! -f "$BIN_PATH" ]]; then
  echo "Error: compiled binary not found at $BIN_PATH"
  exit 1
fi

rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/AriaMac"
chmod +x "$APP_DIR/Contents/MacOS/AriaMac"

BIN_ARCH_INFO="$(file "$APP_DIR/Contents/MacOS/AriaMac")"
echo "Compiled binary info: ${BIN_ARCH_INFO}"
if [[ "$BIN_ARCH_INFO" != *"$ARCH"* ]]; then
  echo "Error: expected binary architecture '${ARCH}', got: ${BIN_ARCH_INFO}"
  exit 1
fi

# Force-stamp macOS 26.5 SDK version before codesign so macOS 26/27 enables
# native Liquid Glass sidebar, toolbar capsules, and modern traffic lights.
if command -v vtool >/dev/null 2>&1; then
  vtool -set-build-version macos 14.0 "${SDK_VERSION}" -replace -output "$APP_DIR/Contents/MacOS/AriaMac" "$APP_DIR/Contents/MacOS/AriaMac"
fi
otool -l "$APP_DIR/Contents/MacOS/AriaMac" | grep -A 5 LC_BUILD_VERSION || true

# 1. Compile layered Icon Composer AppIcon.icon -> Assets.car when actool (Xcode) is available,
#    enabling automatic Light / Dark / Clear / Tinted icon backgrounds on macOS 26+.
HAS_ASSETS_CAR=0
ICON_COMPOSER_DIR="$ROOT_DIR/Resources/AppIcon.icon"
ACTOOL_PREFIX=""
if xcrun --find actool >/dev/null 2>&1; then
  ACTOOL_PREFIX="xcrun"
else
  for xdev in /Applications/Xcode*.app/Contents/Developer; do
    if [[ -d "$xdev" ]] && DEVELOPER_DIR="$xdev" xcrun --find actool >/dev/null 2>&1; then
      ACTOOL_PREFIX="env DEVELOPER_DIR=$xdev xcrun"
      break
    fi
  done
fi

if [[ -n "$ACTOOL_PREFIX" ]] && [[ -d "$ICON_COMPOSER_DIR" ]]; then
  ACTOOL_OUT="$ROOT_DIR/.build/actool"
  rm -rf "$ACTOOL_OUT"
  mkdir -p "$ACTOOL_OUT"
  if $ACTOOL_PREFIX actool \
    --compile "$ACTOOL_OUT" \
    --platform macosx \
    --minimum-deployment-target 14.0 \
    --target-device mac \
    --app-icon AppIcon \
    --include-all-app-icons \
    --output-partial-info-plist "$ACTOOL_OUT/partial.plist" \
    "$ICON_COMPOSER_DIR" >/dev/null 2>&1 || \
    $ACTOOL_PREFIX actool \
      --compile "$ACTOOL_OUT" \
      --platform macosx \
      --minimum-deployment-target 26.0 \
      --target-device mac \
      --app-icon AppIcon \
      --include-all-app-icons \
      --output-partial-info-plist "$ACTOOL_OUT/partial.plist" \
      "$ICON_COMPOSER_DIR" >/dev/null 2>&1; then
    if [[ -f "$ACTOOL_OUT/Assets.car" ]]; then
      cp "$ACTOOL_OUT/Assets.car" "$APP_DIR/Contents/Resources/Assets.car"
      HAS_ASSETS_CAR=1
      echo "Compiled Assets.car from AppIcon.icon for dynamic macOS appearance support."
    fi
  else
    echo "Notice: actool skipped or unsupported on current SDK; falling back to AppIcon.icns."
  fi
fi

# 2. Always build legacy AppIcon.icns fallback for pre-Tahoe Finder & Dock compatibility.
ICON_PNG="$ROOT_DIR/Resources/AppIcon.png"
if [[ -f "$ICON_PNG" ]]; then
  ICONSET_DIR="$ROOT_DIR/.build/AppIcon.iconset"
  rm -rf "$ICONSET_DIR"
  mkdir -p "$ICONSET_DIR"
  for sz in 16 32 128 256 512; do
    sips -z $sz $sz "$ICON_PNG" --out "$ICONSET_DIR/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    sips -z $sz2 $sz2 "$ICON_PNG" --out "$ICONSET_DIR/icon_${sz}x${sz}@2x.png" >/dev/null
  done
  iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns" || true
fi

ICON_NAME_PLIST=""
if [[ "$HAS_ASSETS_CAR" -eq 1 ]]; then
  ICON_NAME_PLIST="  <key>CFBundleIconName</key>
  <string>AppIcon</string>"
fi

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>zh_CN</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleExecutable</key>
  <string>AriaMac</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
${ICON_NAME_PLIST}
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.music</string>
  <key>LSMinimumSystemVersion</key>
  <string>14.0</string>
  <key>NSAppTransportSecurity</key>
  <dict>
    <key>NSAllowsArbitraryLoads</key>
    <true/>
  </dict>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$APP_DIR" || true

# 3. Package standard Drag-to-Applications macOS DMG installer
DMG_STAGE="$ROOT_DIR/.build/dmg-stage"
DMG_RW="$ROOT_DIR/.build/${APP_NAME}-temp.dmg"
rm -rf "$DMG_STAGE" "$DMG_RW" "$DMG_PATH"
mkdir -p "$DMG_STAGE"

cp -R "$APP_DIR" "$DMG_STAGE/${APP_NAME}.app"
ln -s /Applications "$DMG_STAGE/Applications"

BG_PNG="$ROOT_DIR/Resources/dmg-background.png"
if [[ -f "$BG_PNG" ]]; then
  mkdir -p "$DMG_STAGE/.background"
  cp "$BG_PNG" "$DMG_STAGE/.background/background.png"
fi

if [[ -f "$APP_DIR/Contents/Resources/AppIcon.icns" ]]; then
  cp "$APP_DIR/Contents/Resources/AppIcon.icns" "$DMG_STAGE/.VolumeIcon.icns"
fi

STAGE_MB=$(du -sm "$DMG_STAGE" | awk '{print $1 + 48}')
hdiutil create \
  -volname "$APP_NAME" \
  -srcfolder "$DMG_STAGE" \
  -fs HFS+ \
  -fsargs "-c c=64,a=16,e=16" \
  -format UDRW \
  -size "${STAGE_MB}m" \
  "$DMG_RW"

ATTACH_OUT=$(hdiutil attach -readwrite -noverify -noautoopen "$DMG_RW")
DEVICE=$(echo "$ATTACH_OUT" | awk '/^\/dev\// {print $1; exit}')
MOUNT_DIR=$(echo "$ATTACH_OUT" | awk -F'\t' '/\/Volumes\// {print $NF; exit}')
if [[ -z "$MOUNT_DIR" ]]; then
  MOUNT_DIR="/Volumes/${APP_NAME}"
fi

# Apply custom volume icon attribute & hide internal background files
if [[ -f "$MOUNT_DIR/.VolumeIcon.icns" ]]; then
  if command -v SetFile >/dev/null 2>&1; then
    SetFile -a C "$MOUNT_DIR" || true
  elif xcrun --find SetFile >/dev/null 2>&1; then
    xcrun SetFile -a C "$MOUNT_DIR" || true
  fi
  chflags hidden "$MOUNT_DIR/.VolumeIcon.icns" || true
fi
if [[ -d "$MOUNT_DIR/.background" ]]; then
  chflags hidden "$MOUNT_DIR/.background" || true
fi

# Configure Finder drag-and-drop window layout (skip on headless CI to prevent busy volume)
if [[ "${CI:-}" != "true" ]] && command -v osascript >/dev/null 2>&1; then
  AS_SCRIPT=$(cat <<APPLESCRIPT
tell application "Finder"
  tell disk "${APP_NAME}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 540}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 112
    set text size of viewOptions to 13
    try
      set background picture of viewOptions to file ".background:background.png"
    end try
    set position of item "${APP_NAME}.app" of container window to {185, 195}
    set position of item "Applications" of container window to {475, 195}
    close
    open
    update without registering applications
    delay 2
  end tell
end tell
APPLESCRIPT
)
  python3 - "$AS_SCRIPT" <<'PY' || true
import subprocess, sys
try:
    subprocess.run(["osascript", "-e", sys.argv[1]], timeout=20, check=False)
except Exception as e:
    print("Finder DMG styling skipped or timed out:", e)
PY
fi

sync
sleep 1
detached=0
for attempt in 1 2 3 4 5; do
  if hdiutil detach "$DEVICE" >/dev/null 2>&1 || hdiutil detach -force "$DEVICE" >/dev/null 2>&1; then
    detached=1
    break
  fi
  sleep 2
done
if [[ "$detached" -ne 1 ]]; then
  hdiutil detach -force "$DEVICE"
fi

hdiutil convert "$DMG_RW" -format UDZO -imagekey zlib-level=9 -o "$DMG_PATH"
rm -rf "$DMG_RW" "$DMG_STAGE"

echo "Created macOS app: $APP_DIR"
echo "Created macOS installer DMG: $DMG_PATH"
