# Windows MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prepare the existing Tauri app for an unsigned Windows MVP build and manual test pass.

**Architecture:** Keep the current Tauri v2 app structure. Make only release-readiness changes: Windows bundle configuration, documentation, and verification commands. Do not change recording, transcription, hotkey, paste, history, or UI behavior unless a Windows build/test failure proves it is necessary.

**Tech Stack:** Tauri v2, Rust, React, TypeScript, Vite, Windows VM/manual test.

---

## File Map

- Modify: `src-tauri/tauri.conf.json`  
  Disable the current Windows signing command if it blocks unsigned local Windows builds.

- Modify: `README.md`  
  Add Windows setup, build, install, and manual test instructions.

- Modify: `docs/DEVELOPMENT_NOTES.md`  
  Record the Windows MVP decision and checks.

- Modify: `docs/TECHNICAL_SPEC.md`  
  Record that the first Windows MVP is unsigned and manually verified.

## Task 1: Windows Bundle Config

**Files:**

- Modify: `src-tauri/tauri.conf.json`

- [ ] **Step 1: Inspect current Windows bundle config**

Run:

```bash
node -e "const c=require('./src-tauri/tauri.conf.json'); console.log(JSON.stringify(c.bundle.windows,null,2))"
```

Expected:

```text
The current Windows bundle settings are printed.
```

- [ ] **Step 2: Remove blocking Windows signing command**

Change `src-tauri/tauri.conf.json` so the Windows bundle config is an empty object:

```json
"windows": {}
```

Expected:

```text
Unsigned Windows builds do not require nanowhisper-sign.cmd.
```

- [ ] **Step 3: Validate JSON**

Run:

```bash
node -e "JSON.parse(require('fs').readFileSync('src-tauri/tauri.conf.json','utf8')); console.log('tauri.conf.json ok')"
```

Expected:

```text
tauri.conf.json ok
```

## Task 2: Windows Documentation

**Files:**

- Modify: `README.md`
- Modify: `docs/DEVELOPMENT_NOTES.md`
- Modify: `docs/TECHNICAL_SPEC.md`

- [ ] **Step 1: Add README Windows instructions**

Add a Windows section that includes:

```md
## Сборка установщика для Windows

Первый Windows MVP собирается без code signing certificate. Windows может показать SmartScreen-предупреждение, потому что установщик не подписан.

На Windows VM установите:

- Node.js LTS
- Rust через `https://rustup.rs/`
- Microsoft Visual Studio Build Tools с компонентом `Desktop development with C++`
- WebView2 Runtime, если он не установлен

Команды:

```bash
npm install
npm run build
npm run tauri build
```

После сборки проверьте папку:

```text
src-tauri/target/release/bundle/
```
```

Expected:

```text
README explains how to build the Windows installer.
```

- [ ] **Step 2: Add Windows manual checklist to development notes**

Add the manual checklist from the design document to `docs/DEVELOPMENT_NOTES.md`.

Expected:

```text
Project notes record what must be checked on Windows.
```

- [ ] **Step 3: Record unsigned Windows MVP decision in technical spec**

Add a short note to the Windows section:

```md
Первый Windows MVP можно собрать без подписи. Это нормально для ручной проверки, но перед широкой публикацией желательно добавить code signing certificate.
```

Expected:

```text
The technical spec records the unsigned MVP decision.
```

## Task 3: Local Verification

**Files:**

- No source files changed.

- [ ] **Step 1: Run frontend build**

Run:

```bash
npm run build
```

Expected:

```text
Build exits successfully.
```

- [ ] **Step 2: Run Rust formatting check**

Run:

```bash
cd src-tauri && cargo fmt -- --check
```

Expected:

```text
Command exits successfully.
```

- [ ] **Step 3: Run Rust tests**

Run:

```bash
cd src-tauri && cargo test
```

Expected:

```text
All tests pass.
```

- [ ] **Step 4: Run Rust build**

Run:

```bash
cd src-tauri && cargo build
```

Expected:

```text
Build exits successfully.
```

## Task 4: Windows VM Handoff

**Files:**

- No source files changed.

- [ ] **Step 1: Give Windows VM commands to the user**

Commands:

```bash
git pull
npm install
npm run build
npm run tauri build
```

Expected:

```text
User runs the commands inside Windows VM and sends any errors back.
```

- [ ] **Step 2: Ask user to run manual Windows checklist**

Checklist:

```text
Launch, tray, OpenAI key check, microphone list, record, stop, overlay, transcribe, paste into Notepad, history, tray exit.
```

Expected:

```text
Windows behavior is confirmed manually before publishing the installer.
```

## Self-Review

- Spec coverage: the plan covers unsigned Windows bundle config, docs, local checks, and Windows VM handoff.
- Placeholder scan: no TBD/TODO placeholders are present.
- Type consistency: no new code types or APIs are introduced.
