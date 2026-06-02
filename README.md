# Voice Dictation Assistant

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

## Документы проекта

- `docs/TECHNICAL_SPEC.md` - техническое задание простым языком.
- `docs/superpowers/plans/2026-06-02-voice-dictation-assistant.md` - пошаговый план реализации.
- `docs/DEVELOPMENT_NOTES.md` - заметки по разработке, проверкам и известным блокерам.

## Лицензия

Проект основан на NanoWhisper, лицензия базы: Apache-2.0.
