# Голосовая клавиатура

Небольшое desktop-приложение для голосовой диктовки на macOS и Windows.

Пользователь ставит курсор в любое поле ввода, нажимает горячую клавишу, диктует текст, повторно нажимает горячую клавишу, а приложение отправляет аудио в OpenAI Speech-to-Text API и вставляет готовый текст в активное поле.

## MVP

- Desktop-приложение без регистрации, сайта и backend-сервера.
- База проекта: NanoWhisper.
- Стек: Tauri v2, Rust, React, TypeScript, Vite.
- Модель транскрибации: `gpt-4o-transcribe`.
- Текст вставляется через буфер обмена и paste shortcut.
- Приложение не должно нажимать Enter автоматически.

## Локальный запуск

Установить зависимости:

```bash
npm install
```

Проверить frontend-сборку:

```bash
npm run build
```

Запустить desktop-приложение:

```bash
npm run tauri dev
```

Для Tauri backend нужен Rust:

```bash
rustc --version
cargo --version
```

Если Rust не установлен, установить его можно через `https://rustup.rs/`.

## Сборка установщика для macOS

Собрать universal `.dmg` для Apple Silicon и Intel Mac:

```bash
rustup target add x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin --bundles dmg,app
```

Готовый файл:

```text
release/Голосовая клавиатура_0.1.29_universal.dmg
```

Сейчас приложение собирается без Apple Developer ID и notarization. На чужом Mac его нужно открывать так:

1. Открыть `.dmg`.
2. Перетащить `Голосовая клавиатура.app` в `Applications`.
3. В `Applications` нажать по приложению правой кнопкой.
4. Выбрать `Открыть`.
5. Подтвердить запуск.

После первого запуска macOS обычно запоминает разрешение.

## Документы проекта

- `docs/TECHNICAL_SPEC.md` - техническое задание простым языком.
- `docs/superpowers/plans/2026-06-02-voice-dictation-assistant.md` - пошаговый план реализации.
- `docs/DEVELOPMENT_NOTES.md` - заметки по разработке, проверкам и известным блокерам.

## Лицензия

Проект основан на NanoWhisper, лицензия базы: Apache-2.0.
