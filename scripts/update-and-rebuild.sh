#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TINYASR_DIR="$ROOT_DIR/vendor/tinyasr"
MODELS_DIR="$ROOT_DIR/vendor/models"

if [ -d "$ROOT_DIR/.git" ] && [ -z "$(git -C "$ROOT_DIR" status --porcelain 2>/dev/null)" ]; then
    echo "==> Проверка обновлений кода Говоруна..."
    git -C "$ROOT_DIR" pull --ff-only 2>/dev/null || true
fi

echo "==> Обновление исходников dkaraush/tinyasr..."
if [ -d "$TINYASR_DIR/.git" ]; then
    git -C "$TINYASR_DIR" sparse-checkout set --no-cone '/*' '!/*/' '/include/' '/src/'
    git -C "$TINYASR_DIR" fetch --depth 1 origin main
    git -C "$TINYASR_DIR" checkout -B main origin/main
else
    bash "$ROOT_DIR/scripts/fetch-and-build-tinyasr.sh"
    git -C "$TINYASR_DIR" fetch --depth 1 origin main
    git -C "$TINYASR_DIR" checkout -B main origin/main
fi

echo "==> Обновление базовых моделей (en-ru-uk + silero_vad)..."
mkdir -p "$MODELS_DIR"
download_and_unpack() {
    local gz_name="$1"
    local url="https://github.com/dkaraush/tinyasr/raw/main/models/$gz_name"
    local dst="$MODELS_DIR/$gz_name"
    local tmp="$dst.tmp.$$"
    curl -fSL -o "$tmp" "$url"
    if ! gzip -t "$tmp"; then
        rm -f "$tmp"
        echo "ОШИБКА: повреждённый архив $gz_name" >&2
        exit 1
    fi
    mv -f "$tmp" "$dst"
    gunzip -kf "$dst"
}
download_and_unpack "en-ru-uk.tzf.gz"
download_and_unpack "silero_vad.onnx.gz"

cp "$TINYASR_DIR/include/tinyasr.h" "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h"

echo "==> Пересборка libtinyasr.a..."
(cd "$TINYASR_DIR" && cargo build --release --features c-api)

echo "==> Пересборка Govorun.app..."
bash "$ROOT_DIR/scripts/build-app.sh"

if [ -d "/Applications/Govorun.app" ]; then
    echo "==> Обновление /Applications/Govorun.app..."
    osascript -e 'tell application "Govorun" to quit' 2>/dev/null || true
    sleep 0.4
    pkill -x Govorun 2>/dev/null || true
    sleep 0.4
    rm -rf /Applications/Govorun.app
    cp -R "$ROOT_DIR/dist/Govorun.app" /Applications/Govorun.app
    xattr -dr com.apple.quarantine /Applications/Govorun.app 2>/dev/null || true
    open /Applications/Govorun.app
fi

echo "==> Обновление завершено!"
