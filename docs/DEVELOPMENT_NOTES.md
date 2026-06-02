# Development Notes

## 2026-06-02 - старт реализации

### Что сделано

- В рабочую папку перенесена база NanoWhisper.
- Сохранены документы проекта:
  - `docs/TECHNICAL_SPEC.md`
  - `docs/superpowers/plans/2026-06-02-voice-dictation-assistant.md`
- Создан локальный Git-репозиторий на ветке `feature/voice-dictation-assistant`.
- Установлены npm-зависимости.
- Базовая frontend-сборка выполнена успешно.
- Приложение переименовано в `Voice Dictation Assistant`.
- Updater отключён для MVP.
- Установлен Rust toolchain через `rustup`.
- Удалён остаточный `updater:default` permission из Tauri capabilities.

### Проверки

```bash
node --version
npm --version
npx tauri --version
npm run build
```

Результат:

- `Node.js`: `v20.20.1`
- `npm`: `10.8.2`
- `tauri-cli`: `2.10.1`
- `rustc`: `1.96.0`
- `cargo`: `1.96.0`
- `npm run build`: успешно
- `npm run build` после переименования: успешно
- `npm run build` после удаления updater: успешно
- `cargo test`: успешно, 4 теста пройдены
- `cargo build`: успешно

### Коммиты

- `22dd3a1 chore: import NanoWhisper base`
- `0288124 chore: rename app to Voice Dictation Assistant`
- `0d4ec9a chore: remove updater from MVP`
- `62c1434 docs: record phase 1 progress`

### Блокеры

- Блокер с отсутствующим Rust снят.
- После удаления updater первая Rust-сборка упала из-за старой строки `updater:default` в `src-tauri/capabilities/default.json`.
- Причина: updater-плагин был удалён из зависимостей и builder, но permission остался в capabilities.
- Исправление: `updater:default` удалён из capabilities, затем повторно выполнены:

```bash
cd src-tauri
cargo test
cargo build
```

### Примечания по окружению

Если в новом терминале `cargo` не найден, нужно подключить Rust окружение:

```bash
. "$HOME/.cargo/env"
```
