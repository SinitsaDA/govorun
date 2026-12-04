# TinyDictate (`tiny-dictate`)

Нативное приложение для macOS (строка меню) для полностью локальной голосовой диктовки на базе `dkaraush/tinyasr` (Zipformer2 + Silero VAD).

## Архитектура
- **Язык UI и системной интеграции:** Swift / SwiftUI (macOS menu bar app, без иконки в Dock).
- **Движок распознавания речи:** `dkaraush/tinyasr` (Rust → статическая библиотека `libtinyasr.a` + C-API `include/tinyasr.h`, лицензия GPL-3.0-or-later).
- **Модели:** `en-ru-uk.tzf` (~32 МБ в `.gz`) и `silero_vad.onnx` (~2 МБ) — не коммитятся в git (скачиваются скриптом сборки в `vendor/models/` и упаковываются внутрь `TinyDictate.app/Contents/Resources/Models/`).

## Правила проекта
- Не коммитить бинарные артефакты сборки, скачанные модели и исходники стороннего репозитория (`vendor/`, `.build/`, `dist/`, `*.tzf`, `*.onnx`, `*.a`).
- После каждого законченного этапа — коммит на русском и проверка отправки в `gitea` (`SinitsaDA/tiny-dictate`).
- Ключи, токены и личные данные не хранить в репозитории.
