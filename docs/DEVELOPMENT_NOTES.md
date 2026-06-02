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
- `npm run build`: успешно
- `npm run build` после переименования: успешно
- `npm run build` после удаления updater: успешно

### Коммиты

- `22dd3a1 chore: import NanoWhisper base`
- `0288124 chore: rename app to Voice Dictation Assistant`
- `0d4ec9a chore: remove updater from MVP`

### Блокеры

- `rustc` и `cargo` сейчас не найдены в окружении.
- Из-за этого пока нельзя выполнить:

```bash
cd src-tauri
cargo test
cargo build
```

### Как исправить блокер

Установить Rust через `https://rustup.rs/`, затем открыть новый терминал и проверить:

```bash
rustc --version
cargo --version
```

После этого нужно повторить Rust-проверки из плана.
