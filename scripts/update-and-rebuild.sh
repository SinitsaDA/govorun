#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TINYASR_DIR="$ROOT_DIR/vendor/tinyasr"
MODELS_DIR="$ROOT_DIR/vendor/models"

echo "==> Обновление исходников dkaraush/tinyasr..."
if [ -d "$TINYASR_DIR/.git" ]; then
    git -C "$TINYASR_DIR" fetch --depth 1 origin main
    git -C "$TINYASR_DIR" reset --hard origin/main
else
    bash "$ROOT_DIR/scripts/fetch-and-build-tinyasr.sh"
fi

echo "==> Обновление базовых моделей (en-ru-uk + silero_vad)..."
mkdir -p "$MODELS_DIR"
curl -fSL -o "$MODELS_DIR/en-ru-uk.tzf.gz" "https://github.com/dkaraush/tinyasr/raw/main/models/en-ru-uk.tzf.gz"
curl -fSL -o "$MODELS_DIR/silero_vad.onnx.gz" "https://github.com/dkaraush/tinyasr/raw/main/models/silero_vad.onnx.gz"
gunzip -kf "$MODELS_DIR/en-ru-uk.tzf.gz" "$MODELS_DIR/silero_vad.onnx.gz"

cp "$TINYASR_DIR/include/tinyasr.h" "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h"

echo "==> Пересборка libtinyasr.a..."
(cd "$TINYASR_DIR" && cargo build --release --features c-api)

echo "==> Пересборка TinyDictate.app..."
bash "$ROOT_DIR/scripts/build-app.sh"

if [ -d "/Applications/TinyDictate.app" ]; then
    echo "==> Обновление /Applications/TinyDictate.app..."
    pkill -x TinyDictate 2>/dev/null || true
    sleep 0.5
    rm -rf /Applications/TinyDictate.app
    cp -R "$ROOT_DIR/dist/TinyDictate.app" /Applications/TinyDictate.app
    open /Applications/TinyDictate.app
fi

echo "==> Обновление завершено!"
