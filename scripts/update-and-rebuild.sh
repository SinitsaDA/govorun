#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

if [ -d "$ROOT_DIR/.git" ] && [ -z "$(git -C "$ROOT_DIR" status --porcelain 2>/dev/null)" ]; then
    echo "==> Проверка обновлений кода Говоруна..."
    git -C "$ROOT_DIR" pull --ff-only 2>/dev/null || true
fi

# Собираем только проверенный, API-совместимый коммит tinyasr и проверенные по SHA-256 модели
# (чтобы ломающие изменения в upstream main dkaraush/tinyasr никогда не ломали сборку).
bash "$ROOT_DIR/scripts/fetch-and-build-tinyasr.sh"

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
