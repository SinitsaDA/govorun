#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VENDOR_DIR="$ROOT_DIR/vendor"
TINYASR_DIR="$VENDOR_DIR/tinyasr"
MODELS_DIR="$VENDOR_DIR/models"

# Pinned verified commit and model SHA-256 checksums for reproducible builds
TINYASR_COMMIT="${TINYASR_COMMIT:-27a9038d667b49350b529dfcadb45c210f98be75}"
MODEL_EN_RU_UK_SHA256="${MODEL_EN_RU_UK_SHA256:-5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53}"
MODEL_VAD_SHA256="${MODEL_VAD_SHA256:-4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13}"

mkdir -p "$MODELS_DIR"

verify_sha256() {
    local file="$1"
    local expected="$2"
    local actual
    actual="$(shasum -a 256 "$file" | awk '{print $1}')"
    if [ "$actual" != "$expected" ]; then
        echo "ОШИБКА: несовпадение SHA-256 для $file!" >&2
        echo "  ожидалось: $expected" >&2
        echo "  получено:  $actual" >&2
        rm -f "$file"
        exit 1
    fi
}

check_sha256_quiet() {
    local file="$1"
    local expected="$2"
    [ -f "$file" ] || return 1
    local actual
    actual="$(shasum -a 256 "$file" | awk '{print $1}')"
    [ "$actual" = "$expected" ]
}

if [ ! -d "$TINYASR_DIR/.git" ]; then
    echo "==> Клонирование dkaraush/tinyasr (зафиксированный коммит ${TINYASR_COMMIT:0:7})..."
    git clone --depth 1 --filter=blob:none --sparse https://github.com/dkaraush/tinyasr.git "$TINYASR_DIR"
    (
        cd "$TINYASR_DIR"
        git sparse-checkout set --no-cone '/*' '!/*/' '/include/' '/src/'
        git fetch --depth 1 origin "$TINYASR_COMMIT"
        git checkout --detach "$TINYASR_COMMIT"
    )
else
    CURRENT_COMMIT="$(git -C "$TINYASR_DIR" rev-parse HEAD 2>/dev/null || echo "")"
    if [ "$CURRENT_COMMIT" != "$TINYASR_COMMIT" ]; then
        echo "==> Обновление dkaraush/tinyasr до коммита ${TINYASR_COMMIT:0:7}..."
        (
            cd "$TINYASR_DIR"
            git sparse-checkout set --no-cone '/*' '!/*/' '/include/' '/src/'
            git fetch --depth 1 origin "$TINYASR_COMMIT"
            git checkout --detach "$TINYASR_COMMIT"
        )
    fi
fi

if ! check_sha256_quiet "$MODELS_DIR/en-ru-uk.tzf.gz" "$MODEL_EN_RU_UK_SHA256" || [ ! -f "$MODELS_DIR/en-ru-uk.tzf" ]; then
    echo "==> Скачивание и проверка модели en-ru-uk.tzf.gz..."
    curl -fSL -o "$MODELS_DIR/en-ru-uk.tzf.gz" "https://github.com/dkaraush/tinyasr/raw/${TINYASR_COMMIT}/models/en-ru-uk.tzf.gz"
    verify_sha256 "$MODELS_DIR/en-ru-uk.tzf.gz" "$MODEL_EN_RU_UK_SHA256"
    gunzip -kf "$MODELS_DIR/en-ru-uk.tzf.gz"
fi

if ! check_sha256_quiet "$MODELS_DIR/silero_vad.onnx.gz" "$MODEL_VAD_SHA256" || [ ! -f "$MODELS_DIR/silero_vad.onnx" ]; then
    echo "==> Скачивание и проверка silero_vad.onnx.gz..."
    curl -fSL -o "$MODELS_DIR/silero_vad.onnx.gz" "https://github.com/dkaraush/tinyasr/raw/${TINYASR_COMMIT}/models/silero_vad.onnx.gz"
    verify_sha256 "$MODELS_DIR/silero_vad.onnx.gz" "$MODEL_VAD_SHA256"
    gunzip -kf "$MODELS_DIR/silero_vad.onnx.gz"
fi

cp "$TINYASR_DIR/include/tinyasr.h" "$ROOT_DIR/Sources/CTinyASR/include/tinyasr.h"

echo "==> Сборка libtinyasr.a (release, c-api)..."
(cd "$TINYASR_DIR" && cargo build --release --features c-api)

echo "==> Готово: $TINYASR_DIR/target/release/libtinyasr.a"
ls -lh "$TINYASR_DIR/target/release/libtinyasr.a" "$MODELS_DIR/en-ru-uk.tzf" "$MODELS_DIR/silero_vad.onnx"
