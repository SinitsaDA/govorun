#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Govorun"
BUNDLE_ID="ru.sinitsada.Govorun"
VERSION="${GOVORUN_APP_VERSION:-2.2.4}"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/$APP_NAME.app"
TINYASR_DIR="$ROOT_DIR/vendor/tinyasr"
LIB_PATH="$TINYASR_DIR/target/release/libtinyasr.a"
MODELS_DIR="$ROOT_DIR/vendor/models"

if [ ! -f "$LIB_PATH" ] || [ ! -f "$MODELS_DIR/en-ru-uk.tzf" ] || [ ! -f "$MODELS_DIR/silero_vad.onnx" ]; then
    echo "==> Сначала собираем tinyasr и модели..."
    bash "$ROOT_DIR/scripts/fetch-and-build-tinyasr.sh"
fi

if [ -f "$TINYASR_DIR/include/tinyasr.h" ] && ! cmp -s "$TINYASR_DIR/include/tinyasr.h" "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h"; then
    cp "$TINYASR_DIR/include/tinyasr.h" "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h"
fi

BIN_DIR="$(cd "$ROOT_DIR" && swift build -c release --show-bin-path)"
BIN_PATH="$BIN_DIR/$APP_NAME"
if [ -f "$BIN_PATH" ] && { [ "$LIB_PATH" -nt "$BIN_PATH" ] || [ "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h" -nt "$BIN_PATH" ]; }; then
    echo "==> Обнаружена новая libtinyasr.a — перелинковка бинарника..."
    rm -f "$BIN_PATH"
fi

echo "==> Сборка Swift-приложения ($APP_NAME, release)..."
(cd "$ROOT_DIR" && swift build -c release)

if [ ! -f "$BIN_PATH" ]; then
    echo "Ошибка: бинарник не найден по пути $BIN_PATH" >&2
    exit 1
fi

echo "==> Упаковка $APP_DIR..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources/Models"

cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/$APP_NAME"
cp "$MODELS_DIR/en-ru-uk.tzf" "$APP_DIR/Contents/Resources/Models/en-ru-uk.tzf"
cp "$MODELS_DIR/silero_vad.onnx" "$APP_DIR/Contents/Resources/Models/silero_vad.onnx"

# Record tinyasr build metadata so the app can check for engine and model updates
TINYASR_COMMIT="unknown"
TINYASR_DATE=""
if [ -d "$TINYASR_DIR/.git" ]; then
    TINYASR_COMMIT="$(git -C "$TINYASR_DIR" rev-parse HEAD 2>/dev/null || echo unknown)"
    TINYASR_DATE="$(git -C "$TINYASR_DIR" log -1 --format=%cI 2>/dev/null || echo "")"
fi
BUNDLED_MODEL_SHA=""
if [ -f "$MODELS_DIR/en-ru-uk.tzf.gz" ]; then
    BUNDLED_MODEL_SHA="$(git hash-object "$MODELS_DIR/en-ru-uk.tzf.gz" 2>/dev/null || echo "")"
fi
BUNDLED_VAD_SHA=""
if [ -f "$MODELS_DIR/silero_vad.onnx.gz" ]; then
    BUNDLED_VAD_SHA="$(git hash-object "$MODELS_DIR/silero_vad.onnx.gz" 2>/dev/null || echo "")"
fi

cat > "$APP_DIR/Contents/Resources/TinyASRBuildInfo.json" <<JSON
{
  "tinyasrCommit": "$TINYASR_COMMIT",
  "tinyasrDate": "$TINYASR_DATE",
  "bundledModelSha": "$BUNDLED_MODEL_SHA",
  "bundledVadSha": "$BUNDLED_VAD_SHA"
}
JSON

# Generate AppIcon.icns
ICONSET_DIR="$DIST_DIR/AppIcon.iconset"
rm -rf "$ICONSET_DIR"
swift "$ROOT_DIR/scripts/make-icon.swift" "$ICONSET_DIR"
iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET_DIR"

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>ru</string>
    <key>CFBundleExecutable</key>
    <string>$APP_NAME</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleVersion</key>
    <string>9</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSMicrophoneUsageDescription</key>
    <string>Govorun использует микрофон для локального распознавания речи на вашем Mac. Аудио никуда не отправляется.</string>
</dict>
</plist>
PLIST

SIGN_ID="${GOVORUN_CODESIGN_ID:-}"
SIGN_KEYCHAIN="${GOVORUN_CODESIGN_KEYCHAIN:-}"
SIGN_SHA1="${GOVORUN_CODESIGN_SHA1:-}"

if [ -z "$SIGN_ID" ]; then
    if security find-identity -v -p codesigning 2>/dev/null | grep -q '"Govorun Local Dev"'; then
        SIGN_ID="Govorun Local Dev"
    elif security find-identity -p codesigning 2>/dev/null | grep -q '"Govorun Code Signing"'; then
        SIGN_ID="Govorun Code Signing"
    else
        SIGN_ID="-"
    fi
fi

echo "==> Подпись приложения ($SIGN_ID)..."
CODESIGN_ARGS=(--force --deep --sign "$SIGN_ID")
if [ -n "$SIGN_KEYCHAIN" ]; then
    CODESIGN_ARGS+=(--keychain "$SIGN_KEYCHAIN")
fi

if [[ "$SIGN_ID" == Developer\ ID\ Application* ]] || [ "${GOVORUN_DEVELOPER_ID:-0}" = "1" ]; then
    CODESIGN_ARGS+=(--options runtime --timestamp)
elif [ "$SIGN_ID" != "-" ] && [ -n "$SIGN_SHA1" ]; then
    # Pin designated requirement to the certificate leaf SHA-1 (not per-build cdhash)
    # so macOS TCC preserves Microphone & Accessibility permissions across updates.
    CODESIGN_ARGS+=(-r="designated => identifier \"$BUNDLE_ID\" and certificate leaf = H\"$SIGN_SHA1\"")
fi

codesign "${CODESIGN_ARGS[@]}" "$APP_DIR"
codesign -dv --verbose=2 "$APP_DIR" 2>&1 | grep -E "Authority=|Identifier=|Designated|Signature=" || true

echo "==> Готово! Размер бандла:"
du -sh "$APP_DIR"
