#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VENDOR_DIR="$ROOT_DIR/vendor"
TINYASR_DIR="$VENDOR_DIR/tinyasr"
MODELS_DIR="$VENDOR_DIR/models"
ANDROID_ASSETS_DIR="$ROOT_DIR/android/app/src/main/assets"
ANDROID_MODELS_DIR="$ANDROID_ASSETS_DIR/models"

# Pinned verified commit and model SHA-256 checksums for reproducible builds
TINYASR_COMMIT="${TINYASR_COMMIT:-27a9038d667b49350b529dfcadb45c210f98be75}"
MODEL_EN_RU_UK_SHA256="${MODEL_EN_RU_UK_SHA256:-5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53}"
MODEL_VAD_SHA256="${MODEL_VAD_SHA256:-4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13}"

mkdir -p "$MODELS_DIR" "$ANDROID_MODELS_DIR"

verify_sha256() {
    local file="$1"
    local expected="$2"
    local actual
    if command -v sha256sum >/dev/null 2>&1; then
        actual="$(sha256sum "$file" | awk '{print $1}')"
    else
        actual="$(shasum -a 256 "$file" | awk '{print $1}')"
    fi
    if [ "$actual" != "$expected" ]; then
        echo "ERROR: SHA-256 mismatch for $file!" >&2
        echo "  expected: $expected" >&2
        echo "  actual:   $actual" >&2
        rm -f "$file"
        exit 1
    fi
}

git_blob_sha1() {
    git hash-object "$1"
}

if [ ! -d "$TINYASR_DIR/.git" ]; then
    echo "==> Cloning dkaraush/tinyasr (${TINYASR_COMMIT:0:7})..."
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
        echo "==> Updating dkaraush/tinyasr to ${TINYASR_COMMIT:0:7}..."
        (
            cd "$TINYASR_DIR"
            git sparse-checkout set --no-cone '/*' '!/*/' '/include/' '/src/'
            git fetch --depth 1 origin "$TINYASR_COMMIT"
            git checkout --detach "$TINYASR_COMMIT"
        )
    fi
fi

if [ ! -f "$MODELS_DIR/en-ru-uk.tzf.gz" ]; then
    echo "==> Downloading en-ru-uk.tzf.gz..."
    curl -fSL -o "$MODELS_DIR/en-ru-uk.tzf.gz" "https://github.com/dkaraush/tinyasr/raw/${TINYASR_COMMIT}/models/en-ru-uk.tzf.gz"
fi
verify_sha256 "$MODELS_DIR/en-ru-uk.tzf.gz" "$MODEL_EN_RU_UK_SHA256"

if [ ! -f "$MODELS_DIR/silero_vad.onnx.gz" ]; then
    echo "==> Downloading silero_vad.onnx.gz..."
    curl -fSL -o "$MODELS_DIR/silero_vad.onnx.gz" "https://github.com/dkaraush/tinyasr/raw/${TINYASR_COMMIT}/models/silero_vad.onnx.gz"
fi
verify_sha256 "$MODELS_DIR/silero_vad.onnx.gz" "$MODEL_VAD_SHA256"

# Unpack into vendor/models for Rust host tests
gunzip -kf "$MODELS_DIR/en-ru-uk.tzf.gz"
gunzip -kf "$MODELS_DIR/silero_vad.onnx.gz"

# Copy verified unpacked models into Android APK assets (AAPT2 strips .gz anyway)
rm -f "$ANDROID_MODELS_DIR"/*.gz
cp "$MODELS_DIR/en-ru-uk.tzf" "$ANDROID_MODELS_DIR/en-ru-uk.tzf"
cp "$MODELS_DIR/silero_vad.onnx" "$ANDROID_MODELS_DIR/silero_vad.onnx"

TINYASR_DATE="$(git -C "$TINYASR_DIR" show -s --format=%cI HEAD 2>/dev/null || date -u +%Y-%m-%dT%H:%M:%SZ)"
MODEL_BLOB_SHA="$(git_blob_sha1 "$MODELS_DIR/en-ru-uk.tzf.gz")"
VAD_BLOB_SHA="$(git_blob_sha1 "$MODELS_DIR/silero_vad.onnx.gz")"

cat > "$ANDROID_ASSETS_DIR/TinyASRBuildInfo.json" <<EOF
{
  "tinyasrCommit": "$TINYASR_COMMIT",
  "tinyasrDate": "$TINYASR_DATE",
  "bundledModelSha": "$MODEL_BLOB_SHA",
  "bundledVadSha": "$VAD_BLOB_SHA"
}
EOF

echo "==> Android assets ready:"
ls -lh "$ANDROID_MODELS_DIR/en-ru-uk.tzf" "$ANDROID_MODELS_DIR/silero_vad.onnx" "$ANDROID_ASSETS_DIR/TinyASRBuildInfo.json"
