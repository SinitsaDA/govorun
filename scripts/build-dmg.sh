#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Govorun"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/$APP_NAME.app"

if [ ! -d "$APP_DIR" ]; then
    bash "$ROOT_DIR/scripts/build-app.sh"
fi

VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP_DIR/Contents/Info.plist")"
ARCH="$(uname -m)"
DMG_NAME="${APP_NAME}-${VERSION}-${ARCH}.dmg"
DMG_PATH="$DIST_DIR/$DMG_NAME"
STAGE_DIR="$DIST_DIR/dmg-staging"

echo "==> Подготовка содержимого DMG ($DMG_NAME)..."
rm -rf "$STAGE_DIR" "$DMG_PATH"
mkdir -p "$STAGE_DIR"

cp -R "$APP_DIR" "$STAGE_DIR/$APP_NAME.app"
ln -s /Applications "$STAGE_DIR/Applications"

cat > "$STAGE_DIR/КАК ОТКРЫТЬ.txt" <<'TXT'
Govorun — установка и первый запуск на macOS
============================================

1. Перетащите Govorun.app в папку Applications (Программы).

2. Если macOS показывает окно «Файл "Govorun" не был открыт» (приложение
   распространяется бесплатно без платного сертификата Apple Developer ID):

   Способ 1 (без Терминала):
   • Нажмите «Готово» в окне предупреждения.
   • Откройте «Системные настройки» → «Конфиденциальность и безопасность».
   • Пролистайте вниз и нажмите «Всё равно открыть» напротив Govorun.

   Способ 2 (одной командой в Терминале):
   xattr -dr com.apple.quarantine /Applications/Govorun.app

3. После запуска выдайте два разрешения в «Конфиденциальность и безопасность»:
   • Микрофон — для локальной записи речи (аудио никуда не отправляется).
   • Универсальный доступ (Accessibility) — для горячей клавиши и авто-вставки.

Исходный код и релизы: https://github.com/SinitsaDA/govorun
TXT

echo "==> Создание сжатого образа $DMG_PATH..."
hdiutil create \
    -volname "$APP_NAME $VERSION" \
    -srcfolder "$STAGE_DIR" \
    -ov \
    -format UDZO \
    -imagekey zlib-level=9 \
    "$DMG_PATH"

rm -rf "$STAGE_DIR"

echo "==> Готово:"
ls -lh "$DMG_PATH"
shasum -a 256 "$DMG_PATH"
