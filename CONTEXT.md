# Контекст проекта TinyDictate

## Цель
Лёгкое нативное приложение для macOS в строке меню для офлайн-диктовки (Speech-to-Text) на базе `dkaraush/tinyasr` с автоматической расстановкой знаков препинания и встроенным обновлением языковых моделей.

## Текущее состояние и следующий шаг
- **Сделано:**
  - Реализовано нативное приложение **TinyDictate v1.1.0** на SwiftUI + `dkaraush/tinyasr` (`libtinyasr.a` + GCD на P-ядрах Apple Silicon).
  - Добавлен `ModelManager` и вкладка **«Модели»**: проверка обновлений `dkaraush/tinyasr` через GitHub API, скачивание любых языковых пакетов (`.tzf.gz`) и `silero_vad.onnx.gz` в `~/Library/Application Support/TinyDictate/Models/`, валидация через `tinyasr_load`, горячая перезагрузка без перезапуска, динамический список языков, контроль коммита движка и скрипт `scripts/update-and-rebuild.sh`.
  - Добавлена полная лицензия GPL-3.0 (`LICENSE`) и публичный `README.md`.
  - Установлена версия v1.1.0 в `/Applications/TinyDictate.app` (42 МБ), проверена автотестом (`--self-test`, 81 мс).
  - Репозиторий опубликован публично на GitHub (`SinitsaDA/tiny-dictate`) и синхронизирован с приватным Gitea (`gitea`).
- **Следующий шаг:** при желании — добавить GitHub Releases с готовыми `.dmg`/`.zip` сборками или живое потоковое отображение текста во время диктовки.
