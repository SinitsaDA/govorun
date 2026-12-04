#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VENDOR_DIR="$ROOT_DIR/vendor"
TINYASR_DIR="$VENDOR_DIR/tinyasr"
MODELS_DIR="$VENDOR_DIR/models"

mkdir -p "$MODELS_DIR"

if [ ! -d "$TINYASR_DIR/.git" ]; then
    echo "==> Клонирование dkaraush/tinyasr (только код и заголовки)..."
    git clone --depth 1 --filter=blob:none --sparse https://github.com/dkaraush/tinyasr.git "$TINYASR_DIR"
    (cd "$TINYASR_DIR" && git sparse-checkout set src include)
fi

if [ ! -f "$MODELS_DIR/en-ru-uk.tzf" ]; then
    echo "==> Скачивание модели en-ru-uk.tzf.gz..."
    curl -fSL -o "$MODELS_DIR/en-ru-uk.tzf.gz" "https://github.com/dkaraush/tinyasr/raw/main/models/en-ru-uk.tzf.gz"
    gunzip -kf "$MODELS_DIR/en-ru-uk.tzf.gz"
fi

if [ ! -f "$MODELS_DIR/silero_vad.onnx" ]; then
    echo "==> Скачивание silero_vad.onnx.gz..."
    curl -fSL -o "$MODELS_DIR/silero_vad.onnx.gz" "https://github.com/dkaraush/tinyasr/raw/main/models/silero_vad.onnx.gz"
    gunzip -kf "$MODELS_DIR/silero_vad.onnx.gz"
fi

cp "$TINYASR_DIR/include/tinyasr.h" "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h"

echo "==> Сборка libtinyasr.a (release, c-api)..."
(cd "$TINYASR_DIR" && cargo build --release --features c-api)

echo "==> Готово: $TINYASR_DIR/target/release/libtinyasr.a"
ls -lh "$TINYASR_DIR/target/release/libtinyasr.a" "$MODELS_DIR/en-ru-uk.tzf" "$MODELS_DIR/silero_vad.onnx"
